//! Every Patina component: `make gallery`. The first tab has the widgets, the
//! second a web view filling the window (`--features webview`).
//!
//! It's wired up the way an app would be, so it doubles as the reference for
//! how to use the frame (see the steps in `patina::frame`). The features
//! `markdown`, `emoji`, `fallback` and `webview` each add their component.
//!
//! With `PATINA_SCREENSHOT` set to a PNG path it saves a screenshot of its
//! window there and quits (`make screenshot`). `PATINA_SKIN` picks the
//! skin: `light`, `dark` or a skin's name. `PATINA_ROOT` sets the folder
//! tree's root (default: home). `PATINA_SIZE` (`1600x1000`) sets the
//! window's size. At 1100 points wide or more the widgets are in two columns.

use std::path::PathBuf;

use eframe::egui;
use patina::frame::{self, FrameStyle, TitleBar};
use patina::ime;
use patina::kinetic;
use patina::menu::{Entry, Menus, Role};
use patina::skin::{self, Skin};
use patina::tabs::{self, TabAction, TabStrip};
use patina::tree::FolderTree;

fn main() -> eframe::Result {
    // CEF runs its helper processes as this binary (`--features webview`).
    #[cfg(feature = "webview")]
    patina::webview::init();
    let options = eframe::NativeOptions {
        viewport: frame::viewport(
            egui::ViewportBuilder::default()
                .with_title("Patina Gallery")
                .with_app_id("patina-gallery")
                .with_inner_size(window_size())
                .with_min_inner_size([600.0, 400.0]),
            true,
        ),
        wgpu_options: frame::wgpu(),
        ..Default::default()
    };
    eframe::run_native(
        "patina-gallery",
        options,
        Box::new(|cc| Ok(Box::new(Gallery::new(cc)))),
    )
}

/// What the Markdown section shows: a little of everything, tables with
/// links and styled text in their cells included.
#[cfg(feature = "markdown")]
const MARKDOWN: &str = "\
A paragraph with **bold**, *italic*, `code`, ~~strike~~ and a [link](https://github.com/Sector-F-Labs/patina).

- A list
- [x] with a finished task
- [ ] and one to do

> A quote.

| Component | Where | Notes |
| :-- | :-- | --: |
| Frame | [patina::frame](https://docs.rs/patina-ui) | **title bar**, edges |
| Tabs | `patina::tabs` | *closable* |
| Markdown | [patina::markdown](https://docs.rs/patina-ui) | cells render their markdown |

```rust
fn main() {
    println!(\"highlighted code\");
}
```
";

/// What the Code section highlights.
#[cfg(feature = "highlight")]
const CODE: &str = "\
/// Greets someone.
fn greet(name: &str) -> String {
    format!(\"Hello, {name}!\")
}
";

/// Text in scripts egui's fonts lack, which `patina::fallback` draws from the system's fonts.
#[cfg(feature = "fallback")]
const SCRIPTS: &str = "ᚠᚢᚦᚨᚱᚲ · ქართული · አማርኛ · 日本語";

/// What a tab shows.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Widgets,
    Web,
}

/// A title bar tab: its title and what it shows.
struct Tab {
    title: String,
    page: Page,
}

impl AsRef<str> for Tab {
    fn as_ref(&self) -> &str {
        &self.title
    }
}

/// The pane tabs the gallery's pane starts with.
const PANE_TABS: [&str; 3] = ["main.rs", "lib.rs", "Terminal"];

/// The gallery's pane area as it starts: the two files on the left, the terminal on the right.
fn gallery_panes() -> patina::panes::Panes<usize> {
    let mut panes = patina::panes::Panes::default();
    panes.show(0);
    panes.show(1);
    panes.open_beside(2, patina::panes::Side::Right);
    panes.show(0);
    panes
}

struct Gallery {
    custom_frame: bool,
    /// Zoom in percent, and whether the sidebar shows, from the View menu.
    zoom: u32,
    sidebar: bool,
    /// Whether a maximised window squares its corners (off by default).
    square: bool,
    skins: Vec<Skin>,
    /// Index into `skins`.
    skin: usize,
    /// Light, dark or following the desktop, while the skin is Default.
    light_dark: egui::ThemePreference,
    /// Problems loading skins, shown in the status bar until they're fixed.
    skin_errors: Vec<String>,
    /// The latest message for the status bar (ADR-0016).
    status: Option<Status>,
    /// The title bar's tabs, in place of a title, and the one shown.
    tabs: Vec<Tab>,
    tab: usize,
    /// Tabs opened, for naming the next.
    opened: usize,
    /// The pane area in the Widgets page, its tabs indices into `PANE_TABS`.
    panes: patina::panes::Panes<usize>,
    tree: FolderTree,
    current: PathBuf,
    text: String,
    /// The search box, with its shortcut shown while it's empty.
    search: String,
    /// The Pills section: a name, a password, and a password dialog's; which of them has the keys;
    /// which password was sent and when, and which was refused and when (each is refused after a
    /// moment, to show the spinner, the error and the shake).
    pills: [patina::pill::Field; 3],
    pill_focus: Option<usize>,
    sent: Option<(usize, f64)>,
    refused: Option<(usize, f64)>,
    value: f32,
    /// The Colour row's colour.
    ink: egui::Color32,
    checked: bool,
    radio: usize,
    choice: usize,
    /// The drop-downs: a device, from a list with a default first, and a channel.
    device: Option<usize>,
    channel: usize,
    /// The Markdown section: a read-only document (`--features markdown`).
    #[cfg(feature = "markdown")]
    markdown: patina::markdown::Editor,
    /// The Web view tab's page (`--features webview`).
    #[cfg(feature = "webview")]
    web: Option<patina::webview::WebView>,
    /// Where to save a screenshot, and whether one has been asked for.
    screenshot: Option<(PathBuf, bool)>,
}

impl Gallery {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        patina::appearance::watch(&cc.egui_ctx);
        let (skins, skin_errors) = load_skins();
        let requested = std::env::var("PATINA_SKIN").unwrap_or_default();
        let light_dark = match requested.as_str() {
            "light" => egui::ThemePreference::Light,
            "dark" => egui::ThemePreference::Dark,
            _ => egui::ThemePreference::System,
        };
        let skin = skins.iter().position(|t| t.name == requested).unwrap_or(0);
        let root = std::env::var_os("PATINA_ROOT")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let label = root
            .file_name()
            .map_or("/".into(), |n| n.to_string_lossy().into_owned());
        #[cfg(feature = "emoji")]
        patina::emoji::install(patina_emoji_font::FONT);
        #[cfg(feature = "markdown")]
        let markdown = {
            patina::markdown::install(&cc.egui_ctx);
            let mut editor = patina::markdown::Editor::new(egui::Id::new("gallery-markdown"));
            editor.load(MARKDOWN);
            editor.set_read_only(true);
            editor
        };
        #[cfg(feature = "webview")]
        let web = {
            let profile = std::env::temp_dir().join("patina-gallery-webview");
            let config = patina::webview::Config::new("https://example.com", profile);
            patina::webview::WebView::new(&cc.egui_ctx, config).ok()
        };
        let gallery = Self {
            custom_frame: true,
            zoom: 100,
            sidebar: true,
            square: false,
            skins,
            skin,
            light_dark,
            skin_errors,
            status: None,
            tabs: vec![
                Tab {
                    title: "Patina Gallery".into(),
                    page: Page::Widgets,
                },
                Tab {
                    title: "Web view".into(),
                    page: Page::Web,
                },
            ],
            tab: 0,
            opened: 2,
            panes: gallery_panes(),
            // Files too, and names starting with a dot, dimmed; `src` open, if there is one.
            tree: {
                let mut tree = FolderTree::new(root.clone(), label)
                    .files(true)
                    .hidden(true);
                tree.open_folders([root.join("src")]);
                tree
            },
            current: root,
            text: "Some text".into(),
            search: String::new(),
            pills: [
                patina::pill::Field::new("Name", false),
                patina::pill::Field::new("Password", true),
                patina::pill::Field::new("Password", true),
            ],
            pill_focus: None,
            sent: None,
            refused: None,
            value: 0.4,
            ink: egui::Color32::from_rgb(0x61, 0x91, 0x6a),
            checked: true,
            radio: 0,
            choice: 0,
            device: None,
            channel: 0,
            #[cfg(feature = "markdown")]
            markdown,
            #[cfg(feature = "webview")]
            web,
            screenshot: std::env::var_os("PATINA_SCREENSHOT").map(|p| (PathBuf::from(p), false)),
        };
        gallery.apply_skin(&cc.egui_ctx);
        gallery
    }

    fn apply_skin(&self, ctx: &egui::Context) {
        let skin = &self.skins[self.skin];
        skin.apply(ctx);
        if skin.follows_desktop() {
            ctx.set_theme(self.light_dark);
        }
    }

    /// The skin menu every app has (ADR-0017): only controls, reporting to the status bar.
    /// The Skin menu's entries (ADR-0017): the skins, light or dark while Default is in use, and
    /// the skins folder.
    fn skin_entries(&self) -> Vec<Entry<MenuAction>> {
        let mut e = Vec::new();
        for (i, skin) in self.skins.iter().enumerate() {
            let label = match &skin.author {
                Some(author) if skin.path.is_some() => format!("{} — {author}", skin.name),
                _ => skin.name.clone(),
            };
            e.push(Entry::item(label, MenuAction::Skin(i)).radio(self.skin == i));
        }
        e.push(Entry::separator());
        let follows = self.skins[self.skin].follows_desktop();
        for (value, label) in [
            (egui::ThemePreference::System, "Follow desktop"),
            (egui::ThemePreference::Light, "Light"),
            (egui::ThemePreference::Dark, "Dark"),
        ] {
            e.push(
                Entry::item(label, MenuAction::Theme(value))
                    .radio(self.light_dark == value)
                    .enabled(follows),
            );
        }
        e.push(Entry::separator());
        e.push(Entry::item("Reload skins", MenuAction::ReloadSkins));
        if skin::app_dir(GALLERY).is_some() {
            e.push(Entry::item(
                "Copy built-in skins to folder",
                MenuAction::ExportSkins,
            ));
            e.push(Entry::item(
                "Open skins folder",
                MenuAction::OpenSkinsFolder,
            ));
        }
        e
    }

    /// Every menu, as data: Patina draws it in the window, or on macOS in the menu bar (ADR-0036).
    fn menus(&self) -> Menus<MenuAction> {
        use egui::{Key, KeyboardShortcut as K, Modifiers as M};
        let zoom = |z: u32| Entry::item(format!("{z}%"), MenuAction::Zoom(z)).radio(self.zoom == z);
        Menus::new()
            .menu(
                "File",
                [
                    Entry::item("New Tab", MenuAction::Tab(TabAction::New)),
                    Entry::item("Close Tab", MenuAction::Tab(TabAction::Close(self.tab)))
                        .enabled(self.tabs.len() > 1),
                    Entry::separator(),
                    Entry::item("About Gallery", MenuAction::About).role(Role::About),
                    Entry::item("Settings…", MenuAction::Settings).role(Role::Settings),
                    Entry::separator(),
                    Entry::item("Quit", MenuAction::Quit).role(Role::Quit),
                ],
            )
            .menu(
                "Edit",
                [
                    Entry::item("Undo", MenuAction::Say("Undo"))
                        .shortcut(K::new(M::COMMAND, Key::Z))
                        .enabled(false),
                    Entry::item("Redo", MenuAction::Say("Redo"))
                        .shortcut(K::new(M::COMMAND | M::SHIFT, Key::Z))
                        .enabled(false),
                    Entry::separator(),
                    Entry::item("Cut", MenuAction::Say("Cut")).shortcut(K::new(M::COMMAND, Key::X)),
                    Entry::item("Copy", MenuAction::Say("Copy"))
                        .shortcut(K::new(M::COMMAND, Key::C)),
                    Entry::item("Paste", MenuAction::Say("Paste"))
                        .shortcut(K::new(M::COMMAND, Key::V)),
                ],
            )
            .menu(
                "View",
                [
                    Entry::item("Patina frame", MenuAction::PatinaFrame).check(self.custom_frame),
                    Entry::separator(),
                    Entry::submenu("Zoom", [zoom(75), zoom(100), zoom(125), zoom(150)]),
                    Entry::item("Reset Zoom", MenuAction::Zoom(100))
                        .shortcut(K::new(M::COMMAND, Key::Num0))
                        .enabled(self.zoom != 100),
                    Entry::separator(),
                    Entry::submenu(
                        "Panels",
                        [
                            Entry::item("Sidebar", MenuAction::Sidebar).check(self.sidebar),
                            Entry::submenu(
                                "Window",
                                [Entry::item(
                                    "Square corners when maximised",
                                    MenuAction::SquareCorners,
                                )
                                .check(self.square)],
                            ),
                        ],
                    ),
                ],
            )
            .menu("Skin", self.skin_entries())
    }

    fn menu_action(&mut self, ctx: &egui::Context, action: MenuAction) {
        let mut changed = false;
        match action {
            MenuAction::Tab(a) => self.tab_action(a),
            MenuAction::About => {
                self.status = Some(Status::info(format!(
                    "Patina gallery {}",
                    env!("CARGO_PKG_VERSION")
                )));
            }
            MenuAction::Settings => self.status = Some(Status::info("Settings…")),
            MenuAction::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            MenuAction::Say(what) => self.status = Some(Status::info(what)),
            MenuAction::PatinaFrame => {
                self.custom_frame = !self.custom_frame;
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!self.custom_frame));
            }
            MenuAction::Zoom(z) => {
                self.zoom = z;
                ctx.set_zoom_factor(z as f32 / 100.0);
            }
            MenuAction::Sidebar => self.sidebar = !self.sidebar,
            MenuAction::SquareCorners => {
                self.square = !self.square;
                frame::set_square_when_maximised(ctx, self.square);
            }
            MenuAction::Skin(i) => {
                self.skin = i;
                changed = true;
            }
            MenuAction::Theme(t) => {
                self.light_dark = t;
                changed = true;
            }
            MenuAction::ReloadSkins => {
                self.reload_skins();
                changed = true;
            }
            MenuAction::ExportSkins => {
                if let Some(dir) = skin::app_dir(GALLERY) {
                    self.status = Some(match skin::export_built_ins(&dir, skin::BUILT_IN) {
                        Ok(export) => {
                            // The copies share the built-ins' names, so after a reload they're
                            // the versions in use.
                            self.reload_skins();
                            changed = true;
                            Status::info(export_summary(&export.copied, &export.skipped))
                        }
                        Err(e) => Status::error(format!("Couldn't copy skins: {e}")),
                    });
                }
            }
            MenuAction::OpenSkinsFolder => {
                if let Some(dir) = skin::app_dir(GALLERY) {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = patina::open::path(&dir);
                }
            }
        }
        if changed {
            self.apply_skin(ctx);
        }
    }

    /// Rescans the built-in and user skins, keeping the one in use by name.
    fn reload_skins(&mut self) {
        let name = self.skins[self.skin].name.clone();
        (self.skins, self.skin_errors) = load_skins();
        self.skin = self.skins.iter().position(|t| t.name == name).unwrap_or(0);
    }

    /// The status bar (ADR-0016): the version, then the latest message coloured by its level,
    /// then the app's own standing information on the right, which the gallery has none of.
    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Just the version: the app's name is already in the title bar and the window list,
            // so repeating it here adds nothing.
            ui.label(
                egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .weak()
                    .small(),
            );
            // Skins that failed to load stay until they load, ahead of any newer message.
            let skin_errors = (!self.skin_errors.is_empty()).then(|| {
                let n = self.skin_errors.len();
                Status::error(format!(
                    "Couldn't load {n} skin{}",
                    if n == 1 { "" } else { "s" }
                ))
            });
            if let Some(status) = skin_errors.as_ref().or(self.status.as_ref()) {
                ui.separator();
                let color = match status.level {
                    Level::Error => ui.visuals().error_fg_color,
                    Level::Warn => ui.visuals().warn_fg_color,
                    Level::Info => ui.visuals().weak_text_color(),
                };
                let resp = ui.label(egui::RichText::new(&status.text).color(color).small());
                if skin_errors.is_some() {
                    resp.on_hover_text(self.skin_errors.join("\n"));
                }
            }
        });
    }

    fn header(
        &mut self,
        ui: &mut egui::Ui,
        style: &FrameStyle,
        span: egui::Rangef,
    ) -> Option<TabAction> {
        let mut action = None;
        let mut menu = None;
        // No title: the tabs take its place.
        TitleBar::new("", style)
            .custom(self.custom_frame)
            .menu_bar(true)
            .span(span)
            .show(
                ui,
                |ui| {
                    // On macOS these are in the menu bar and nothing is drawn here.
                    menu = self.menus().show(ui);
                    action = TabStrip::new(&self.tabs, self.tab, style)
                        .span(span)
                        .show(ui);
                },
                |ui| {
                    let _ = ui.button("Right");
                    ui.label(egui::RichText::new("right-hand controls").weak());
                },
            );
        if let Some(menu) = menu {
            self.menu_action(ui.ctx(), menu);
        }
        action
    }

    /// Opens, shows or closes a tab, keeping at least one.
    fn tab_action(&mut self, action: TabAction) {
        match action {
            TabAction::New => {
                self.opened += 1;
                self.tabs.push(Tab {
                    title: format!("Tab {}", self.opened),
                    page: Page::Widgets,
                });
                self.tab = self.tabs.len() - 1;
            }
            TabAction::Show(i) => self.tab = i,
            TabAction::Close(i) if self.tabs.len() > 1 => {
                self.tabs.remove(i);
                if i < self.tab || self.tab == self.tabs.len() {
                    self.tab -= 1;
                }
            }
            TabAction::Close(_) => {}
        }
    }

    /// The first tab: in two columns when there's room, so one screen shows most of it.
    fn widgets(&mut self, ui: &mut egui::Ui) {
        if ui.available_width() >= 1100.0 {
            ui.columns(2, |cols| {
                let [left, right] = cols else { unreachable!() };
                // Top-down, not justified: justified, a column spreads a paragraph's words out.
                let layout = egui::Layout::top_down(egui::Align::Min);
                left.with_layout(layout, |ui| {
                    self.controls(ui);
                    self.code(ui);
                });
                right.with_layout(layout, |ui| {
                    self.pills(ui);
                    self.document(ui);
                });
            });
        } else {
            self.controls(ui);
            ui.add_space(16.0);
            self.pills(ui);
            self.code(ui);
            self.document(ui);
        }
    }

    /// Stock egui widgets and Patina's small ones, in a grid, and where the folder tree is.
    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.heading("Widgets");
        ui.label("Stock egui widgets in the active visuals; a skin restyles all of these.");
        ui.add_space(8.0);
        egui::Grid::new("widgets")
            .num_columns(2)
            .spacing([24.0, 10.0])
            .show(ui, |ui| {
                ui.label("Buttons");
                ui.horizontal(|ui| {
                    let _ = ui.button("Button");
                    let _ = ui.add(egui::Button::new("Selected").selected(true));
                    let _ = ui.add_enabled(false, egui::Button::new("Disabled"));
                });
                ui.end_row();
                ui.label("Text input");
                ui.horizontal(|ui| {
                    // Beside a row of dialog buttons, to compare their heights: an
                    // input is a button's size (ADR-0034).
                    ui.add(
                        patina::dialog::text_edit(ui, &mut self.text)
                            .hint_text("Text input")
                            .desired_width(200.0),
                    );
                    patina::dialog::buttons(ui);
                    let _ = ui.button("Button");
                    let _ = ui.add(patina::dialog::primary(ui, "Primary"));
                });
                ui.end_row();
                ui.label("Search");
                ui.horizontal(|ui| {
                    // dialog::shortcut_hint: the key that reaches an input, shown in it while it's
                    // empty.
                    let response = ui.add(
                        patina::dialog::text_edit(ui, &mut self.search)
                            .hint_text("Search")
                            .desired_width(200.0),
                    );
                    patina::dialog::shortcut_hint(ui, &response, self.search.is_empty(), "Ctrl+K");
                });
                ui.end_row();
                ui.label("Context menu");
                let response =
                    ui.add(egui::Button::new("Right-click me").sense(egui::Sense::click()));
                patina::menu::context(&response, |ui| {
                    for what in ["Cut", "Copy", "Paste"] {
                        if ui.button(what).clicked() {
                            self.status = Some(Status::info(what));
                            ui.close();
                        }
                    }
                });
                ui.end_row();
                ui.label("Slider");
                ui.add(egui::Slider::new(&mut self.value, 0.0..=1.0));
                ui.end_row();
                ui.label("Colour");
                patina::color::button(ui, &mut self.ink);
                ui.end_row();
                ui.label("Check box");
                ui.checkbox(&mut self.checked, "Checked");
                ui.end_row();
                ui.label("Radio buttons");
                ui.horizontal(|ui| {
                    // A button's height, so each is at least 24 px to click (ADR-0022).
                    ui.spacing_mut().interact_size.y = patina::dialog::BUTTON_HEIGHT;
                    for (i, label) in ["Small", "Medium", "Large"].iter().enumerate() {
                        ui.radio_value(&mut self.radio, i, *label);
                    }
                    ui.add_enabled(false, egui::RadioButton::new(false, "Disabled"));
                });
                ui.end_row();
                ui.label("Choice");
                ui.horizontal(|ui| {
                    for (i, label) in ["One", "Two", "Three"].iter().enumerate() {
                        ui.selectable_value(&mut self.choice, i, *label);
                    }
                });
                ui.end_row();
                ui.label("Drop-down");
                ui.horizontal(|ui| {
                    const DEVICES: [&str; 2] = [
                        "Built-in Audio Analog Stereo",
                        "USB Audio Interface with a very long name",
                    ];
                    let text = self.device.map_or("System Default", |d| DEVICES[d]);
                    patina::dropdown::Dropdown::new("device", text)
                        .width(240.0)
                        .show(ui, |ui| {
                            if ui
                                .selectable_label(self.device.is_none(), "System Default")
                                .clicked()
                            {
                                self.device = None;
                            }
                            ui.separator();
                            for (i, name) in DEVICES.iter().enumerate() {
                                if ui.selectable_label(self.device == Some(i), *name).clicked() {
                                    self.device = Some(i);
                                }
                            }
                        });
                    patina::dropdown::choose(ui, "channel", &mut self.channel, &["Ch 1", "Ch 2"])
                        .on_hover_text("The input channel");
                    let _ = ui.button("Refresh");
                });
                ui.end_row();
                ui.label("Progress");
                ui.add(egui::ProgressBar::new(self.value).show_percentage());
                ui.end_row();
                ui.label("Link");
                ui.hyperlink_to(
                    "Patina on GitHub",
                    "https://github.com/Sector-F-Labs/patina",
                );
                ui.end_row();
                #[cfg(feature = "emoji")]
                {
                    ui.label("Emoji");
                    patina::emoji::label(ui, "Colour emoji 🎨 in text 👋🏽 👨‍👩‍👧 🇸🇪");
                    ui.end_row();
                }
                #[cfg(feature = "fallback")]
                {
                    ui.label("Other scripts");
                    patina::fallback::cover(ui.ctx(), SCRIPTS);
                    ui.label(SCRIPTS);
                    ui.end_row();
                }
            });
        ui.add_space(16.0);
        ui.heading("Folder tree");
        ui.label(format!(
            "In the sidebar, with its filter box and a right-click menu. Selected: {}",
            self.current.display()
        ));
        self.pane(ui);
    }

    /// patina::panes and patina::pane_tabs: a pane area of two panes, each with pane tabs, inside
    /// the window tab that's shown. Tabs and panes drag about; the gap between them resizes.
    fn pane(&mut self, ui: &mut egui::Ui) {
        use patina::pane_tabs::{PaneTabAction, PaneTabs};
        ui.add_space(16.0);
        ui.heading("Pane area");
        ui.label(
            "Window tabs, in the title bar, each hold a whole thing the app opens; its pane area \
             is tiled into panes, whose pane tabs switch what each shows. Drag a tab or a bar.",
        );
        ui.add_space(8.0);
        let size = egui::vec2(ui.available_width().min(520.0), 200.0);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let ui = &mut ui;
        let panes = &mut self.panes;
        let area = patina::panes::PaneArea::begin(ui, "gallery-panes", panes);
        for &(id, rect) in area.tiles() {
            let mut ui = area.pane_ui(ui, id, rect);
            let Some(pane) = panes.pane(id).cloned() else {
                continue;
            };
            let titles: Vec<&str> = pane.items.iter().map(|&i| PANE_TABS[i]).collect();
            let bar = PaneTabs::new(&titles, pane.shown)
                .id_salt(("gallery-pane", id))
                .show(&mut ui);
            for (i, tab) in bar.tabs.iter().enumerate() {
                if tab.drag_started() {
                    area.drag_tab(&ui, pane.items[i]);
                }
            }
            if bar.bar.drag_started() {
                area.drag_pane(&ui, id);
            }
            match bar.action {
                Some(PaneTabAction::Show(i)) => panes.show(pane.items[i]),
                Some(action) => {
                    for i in action.closes(pane.items.len()) {
                        panes.remove(pane.items[i]);
                    }
                }
                None => {}
            }
            egui::Frame::new()
                .inner_margin(12)
                .show(&mut ui, |ui| match pane.shown() {
                    Some(item) => {
                        ui.label(format!("{} is shown in this pane.", PANE_TABS[item]));
                    }
                    None => {
                        if ui.button("Reopen the tabs").clicked() {
                            *panes = gallery_panes();
                        }
                    }
                });
        }
        area.end(ui, panes);
        // The area's outline, as the window's edge would be in an app.
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter()
            .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Outside);
    }

    /// patina::highlight (`--features markdown` brings it).
    fn code(&mut self, ui: &mut egui::Ui) {
        #[cfg(feature = "highlight")]
        {
            ui.add_space(16.0);
            ui.heading("Code");
            ui.label("patina::highlight colours code by its language.");
            ui.add_space(8.0);
            let font = egui::TextStyle::Monospace.resolve(ui.style());
            let job = patina::highlight::layout_job(
                ui,
                egui::Id::new("gallery-code"),
                CODE,
                Some("Rust"),
                &font,
            );
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend))
            });
        }
        #[cfg(not(feature = "highlight"))]
        let _ = ui;
    }

    /// patina::markdown (`--features markdown`).
    fn document(&mut self, ui: &mut egui::Ui) {
        #[cfg(feature = "markdown")]
        {
            ui.add_space(16.0);
            ui.heading("Markdown");
            ui.label(
                "patina::markdown shows a document: headings, lists, tables, code and images.",
            );
            ui.add_space(8.0);
            self.markdown.show(ui);
            if let Some(url) = self.markdown.take_link() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
        #[cfg(not(feature = "markdown"))]
        let _ = ui;
    }

    /// patina::pill: big rounded fields, the password one with its send button, and the buttons
    /// that go with them; then a password dialog: the field at its width and a cross to cancel.
    fn pills(&mut self, ui: &mut egui::Ui) {
        use patina::pill::{self, Look, Tone};
        ui.heading("Pills");
        ui.label(
            "patina::pill, for a login or a setup's steps: fields that keep no copies of a \
             password, and buttons their size. A password sent is checked and refused.",
        );
        ui.add_space(8.0);
        let now = ui.input(|i| i.time);
        // A moment after it's sent, a password is refused.
        if let Some((i, at)) = self.sent {
            if now - at > 1.5 {
                self.sent = None;
                self.refused = Some((i, now));
                self.pills[i].clear();
                self.status = Some(Status::error("Wrong password"));
            } else {
                ui.ctx().request_repaint();
            }
        }
        // Another widget taking the keys takes them from the pills.
        if ui.memory(|m| m.focused().is_some()) {
            self.pill_focus = None;
        }
        let busy = |i: usize, sent: Option<(usize, f64)>| sent.is_some_and(|(s, _)| s == i);
        if let Some(i) = self.pill_focus.filter(|&i| !busy(i, self.sent)) {
            let events = ui.input(|i| i.events.clone());
            if self.pills[i].type_into(&events) && self.refused.is_some_and(|(r, _)| r == i) {
                self.refused = None;
            }
        }
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut clicked = None;
        let mut send = None;

        let response = self.pills[0].show(
            ui,
            pill::SIZE,
            self.pill_focus == Some(0),
            Tone::Normal,
            0.0,
        );
        if response.clicked() {
            clicked = Some(0);
        }
        ui.add_space(8.0);
        let (response, sent) = self.password(ui, 1, pill::SIZE, now, true);
        if response.clicked() {
            clicked = Some(1);
        }
        if sent {
            send = Some(1);
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let ready = !self.pills[0].text.is_empty();
            if pill::button(ui, "Continue", pill::SIZE, Look::Accent, ready).clicked() && ready {
                self.status = Some(Status::info(format!("Continue as {}", self.pills[0].text)));
            }
            if pill::button(ui, "Erase and install", pill::SIZE, Look::Danger, true).clicked() {
                self.status = Some(Status::info("Erase and install"));
            }
        });

        // A password dialog: the same field and send button at the dialog's width, and a cross in
        // the top right corner to cancel. No buttons with words on them.
        ui.add_space(16.0);
        let size = egui::vec2(396.0, pill::SIZE.y);
        let card = egui::Frame::window(ui.style())
            .inner_margin(egui::Margin::symmetric(32, 26))
            .show(ui, |ui| {
                ui.set_width(size.x);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Authentication Required")
                            .size(19.0)
                            .strong(),
                    );
                    ui.label("Authentication is needed to change the system's settings.");
                    ui.add_space(16.0);
                    let (response, sent) = self.password(ui, 2, size, now, true);
                    if response.clicked() {
                        clicked = Some(2);
                    }
                    if sent {
                        send = Some(2);
                    }
                    ui.add_space(8.0);
                    let note = match (self.sent, self.refused) {
                        (Some((2, _)), _) => "Checking…",
                        (_, Some((2, _))) => "Sorry, that didn't work. Try again.",
                        _ => " ",
                    };
                    ui.label(egui::RichText::new(note).size(13.0).weak());
                });
            });
        let corner = card.response.rect.right_top() + egui::vec2(-pill::CLOSE, pill::CLOSE);
        if pill::close(ui, corner).clicked() {
            self.pills[2].clear();
            self.refused = None;
            self.status = Some(Status::info("Cancelled"));
        }

        if let Some(i) = self.pill_focus.filter(|&i| i > 0 && enter) {
            send = Some(i);
        }
        if let Some(i) = send.filter(|&i| !self.pills[i].text.is_empty() && self.sent.is_none()) {
            self.sent = Some((i, now));
        }
        if let Some(i) = clicked {
            self.pill_focus = Some(i);
            ui.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        } else if ui.input(|i| i.pointer.any_pressed()) {
            self.pill_focus = None;
        }
    }

    /// Password field `i`, `size` big, shaken when refused, with a send button if `send`: its
    /// response, and whether the send button was clicked.
    fn password(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        size: egui::Vec2,
        now: f64,
        send: bool,
    ) -> (egui::Response, bool) {
        use patina::pill::{self, Tone};
        let busy = self.sent.is_some_and(|(s, _)| s == i);
        let refused_at = self.refused.filter(|(r, _)| *r == i).map(|(_, at)| at);
        let tone = if refused_at.is_some() {
            Tone::Wrong
        } else if busy {
            Tone::Busy
        } else {
            Tone::Normal
        };
        let shake = refused_at.map_or(0.0, |at| pill::shake((now - at) as f32));
        if shake != 0.0 {
            ui.ctx().request_repaint();
        }
        let (space, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let rect = space.translate(egui::vec2(shake, 0.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let trailing = if send { size.y } else { 0.0 };
        let response =
            self.pills[i].show(&mut child, size, self.pill_focus == Some(i), tone, trailing);
        let ready = !self.pills[i].text.is_empty() && !busy;
        let sent = send && pill::send(&mut child, pill::send_rect(rect), ready, busy).clicked();
        (response, sent)
    }

    /// The Web view tab: a page filling the window under the title bar. `patina::webview` is
    /// Chromium's engine drawn into a texture, with the mouse and keyboard forwarded; links to
    /// other sites open in the browser.
    fn web(&mut self, ui: &mut egui::Ui) {
        #[cfg(feature = "webview")]
        match &mut self.web {
            Some(web) => {
                web.ui(ui);
            }
            None => {
                ui.label("The web view didn't start: libcef.so isn't beside the binary.");
            }
        }
        #[cfg(not(feature = "webview"))]
        ui.label("The web view is built with --features webview (make gallery).");
    }
}

impl Gallery {
    /// In screenshot mode: waits a second for the tree to load, captures the
    /// window, saves it and quits.
    fn take_screenshot(&mut self, ctx: &egui::Context) {
        let Some((path, requested)) = &mut self.screenshot else {
            return;
        };
        ctx.request_repaint();
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [w, h] = image.size;
            let saved = image::RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec())
                .ok_or_else(|| "screenshot has the wrong size".to_string())
                .and_then(|buf| buf.save(&*path).map_err(|e| e.to_string()));
            match saved {
                Ok(()) => eprintln!("saved {}", path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if !*requested && ctx.input(|i| i.time) > 1.0 {
            *requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
    }
}

/// The window's size: 1000×680, or `PATINA_SIZE` (`1600x1000`) for a screenshot.
fn window_size() -> [f32; 2] {
    std::env::var("PATINA_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        })
        .unwrap_or([1000.0, 680.0])
}

/// The gallery's skins folder is `~/.config/patina-gallery/skins`.
const GALLERY: &str = "patina-gallery";

/// A message for the status bar.
struct Status {
    level: Level,
    text: String,
}

/// What the menus ask for.
#[derive(Clone)]
enum MenuAction {
    Tab(TabAction),
    About,
    Settings,
    Quit,
    /// A menu item with nothing behind it but a message in the status bar.
    Say(&'static str),
    PatinaFrame,
    Zoom(u32),
    Sidebar,
    SquareCorners,
    Skin(usize),
    Theme(egui::ThemePreference),
    ReloadSkins,
    ExportSkins,
    OpenSkinsFolder,
}

#[allow(dead_code)] // The gallery has nothing to warn about.
enum Level {
    Error,
    Warn,
    Info,
}

impl Status {
    fn error(text: impl Into<String>) -> Self {
        Status {
            level: Level::Error,
            text: text.into(),
        }
    }

    fn info(text: impl Into<String>) -> Self {
        Status {
            level: Level::Info,
            text: text.into(),
        }
    }
}

/// What Copy built-in skins did, for the status bar.
fn export_summary(copied: &[String], skipped: &[String]) -> String {
    let mut parts = Vec::new();
    if !copied.is_empty() {
        parts.push(format!("Copied {}", copied.join(", ")));
    }
    if !skipped.is_empty() {
        parts.push(format!("kept your existing {}", skipped.join(", ")));
    }
    parts.join("; ")
}

/// Patina's built-in skins and the gallery's own folder.
fn load_skins() -> (Vec<Skin>, Vec<String>) {
    skin::load_all(
        skin::BUILT_IN,
        &skin::app_dir(GALLERY).into_iter().collect::<Vec<_>>(),
    )
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, eframe_frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // The window draws its own frame, so the compositor is asked for its drop shadow (once).
        if self.custom_frame {
            frame::shadow::request(eframe_frame);
        }
        self.tree.poll();
        let style = self.skins[self.skin].frame_style(ui.visuals());
        let radius = if self.custom_frame {
            frame::corner_radius(&ctx, style.radius)
        } else {
            0
        };

        // Taken before the widgets see them.
        let mut action = tabs::keys(&ctx, self.tabs.len(), self.tab);
        let header = frame::header_frame(ui.style(), &style, radius);
        egui::Panel::top("header").frame(header).show(ui, |ui| {
            // The bar's full height, padding and all, for the menus and tabs to fill.
            let span = frame::header_span(ui);
            action = action.or(self.header(ui, &style, span));
        });
        if let Some(action) = action {
            self.tab_action(action);
        }

        // The status bar spans the window, so it comes before the sidebar, and holds both bottom
        // corners.
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .corner_radius(egui::CornerRadius {
                        sw: radius,
                        se: radius,
                        ..Default::default()
                    }),
            )
            .show(ui, |ui| self.status_bar(ui));
        if self.sidebar {
            egui::Panel::left("sidebar")
                .frame(egui::Frame::side_top_panel(ui.style()))
                .default_size(240.0)
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| self.tree.filter_box(ui));
                    let mut said = None;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut menu = |ui: &mut egui::Ui, path: &std::path::Path, folder: bool| {
                            let name = path.file_name().map_or_else(
                                || path.display().to_string(),
                                |n| n.to_string_lossy().into_owned(),
                            );
                            let kind = if folder { "folder" } else { "file" };
                            for what in ["Rename", "Remove"] {
                                if ui.button(what).clicked() {
                                    said = Some(format!("{what} the {kind} {name}"));
                                    ui.close();
                                }
                            }
                        };
                        let current = self.current.clone();
                        if let Some(path) = self.tree.show_with_menu(ui, &current, &mut menu) {
                            self.tree.reveal(&path);
                            self.current = path;
                        }
                    });
                    if let Some(said) = said {
                        self.status = Some(Status::info(said));
                    }
                });
        }

        match self.tabs[self.tab].page {
            // The page fills the panel, edge to edge.
            Page::Web => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(ui.style()).inner_margin(0))
                    .show(ui, |ui| self.web(ui));
            }
            Page::Widgets => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(ui.style()))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| self.widgets(ui));
                    });
            }
        }

        if self.custom_frame {
            frame::edges(&ctx, radius, style.border);
        }
        self.take_screenshot(&ctx);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        frame::clear_color(visuals, self.custom_frame)
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        frame::release_grab(ctx, raw_input);
        ime::drop_repeated_preedits(ctx, raw_input);
        kinetic::glide(ctx, raw_input);
    }
}
