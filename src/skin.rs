//! Skins: TOML files in the suite skin format, which any Patina app can
//! read. Moved from UnAmp (its ADR-0024 and ADR-0008), with the split between
//! Patina and the apps in `docs/adr/0004-skins-in-patina.md`, and the format
//! for skin authors in `docs/skinning.md`.
//!
//! The shared sections (`[colors]`, `[controls]`, `[window]`) mean the same
//! in every app and are read here. Each app keeps its own parts under
//! `[app.<name>]` and reads them with [`Skin::app_section`]; other apps'
//! sections are left alone. For skins it doesn't own, an app lays its sections
//! over them with [`add_ons`].
//!
//! "Default" is stock egui following the desktop's light/dark setting.
//! Others are built in ([`BUILT_IN`], plus any an app adds) or loaded from
//! the app's own skins folder ([`app_dir`]). Each app has its own folder;
//! a skin file still works in any app it's copied into.

use std::path::{Path, PathBuf};

use egui::{Color32, CornerRadius, Shadow, Stroke, Theme as EguiTheme, ThemePreference};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use crate::frame::{FrameStyle, WINDOW_RADIUS};

pub const DEFAULT_SKIN: &str = "Default";
/// The skin format this build reads and writes.
pub const FORMAT: u32 = 1;

/// Skins built into Patina, as (file name, contents), offered by every app.
pub const BUILT_IN: &[(&str, &str)] = &[
    (
        "dark-orange.toml",
        include_str!("../skins/dark-orange.toml"),
    ),
    ("adwaita.toml", include_str!("../skins/adwaita.toml")),
    (
        "catppuccin-mocha.toml",
        include_str!("../skins/catppuccin-mocha.toml"),
    ),
    ("ink.toml", include_str!("../skins/ink.toml")),
    (
        "everforest-dark.toml",
        include_str!("../skins/everforest-dark.toml"),
    ),
    (
        "rose-pine-dawn.toml",
        include_str!("../skins/rose-pine-dawn.toml"),
    ),
    (
        "steam-classic.toml",
        include_str!("../skins/steam-classic.toml"),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Dark,
    Light,
}

/// A skin file. Unknown keys are reported but never fatal, so a skin
/// written for a newer format or another app still loads.
#[derive(Debug, Clone, Deserialize)]
pub struct Skin {
    /// The skin format version; missing means UnAmp's pre-suite format.
    pub format: Option<u32>,
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    /// `None` only for the Default skin, which follows the desktop.
    #[serde(default)]
    pub base: Option<Base>,
    /// Rounding for panels, menus and controls.
    #[serde(default)]
    pub corner_radius: Option<u8>,
    #[serde(default)]
    pub shadows: Option<bool>,
    /// `true` for displays with no colour or greys (Ink): code is drawn in the
    /// text colour, and big buttons are outlined, not filled. See [`monochrome`].
    #[serde(default)]
    pub monochrome: Option<bool>,
    #[serde(default)]
    pub colors: Colors,
    #[serde(default)]
    pub controls: Controls,
    #[serde(default)]
    pub window: WindowSkin,
    /// The desktop bar and the menus that match it.
    #[serde(default)]
    pub bar: BarSkin,
    /// The skin's colours for when the desktop's style is dark. A skin with a
    /// `[dark]` section follows the desktop's light or dark style as Default
    /// does: the top-level sections are its light face, and `base` is ignored.
    #[serde(default)]
    pub dark: Option<Face>,
    /// The `[app.*]` sections, unread until an app asks for its own.
    #[serde(default)]
    pub app: toml::Table,
    /// Where it was loaded from; `None` for built-ins.
    #[serde(skip)]
    pub path: Option<PathBuf>,
    /// Ignored keys and other things worth telling the author.
    #[serde(skip)]
    pub warnings: Vec<String>,
}

/// The colour sections of a skin, as a `[dark]` section repeats them.
/// Each section given replaces the light face's whole section.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Face {
    pub colors: Option<Colors>,
    pub controls: Option<Controls>,
    pub window: Option<WindowSkin>,
}

/// The base palette every app uses.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Colors {
    /// Panels and the windows inside the app.
    pub background: Option<Hex>,
    /// Inset areas: text fields, lists, slider tracks.
    pub surface: Option<Hex>,
    /// Alternate rows in lists.
    pub surface_alt: Option<Hex>,
    pub border: Option<Hex>,
    pub text: Option<Hex>,
    /// Headings, and text on hovered or pressed controls.
    pub text_strong: Option<Hex>,
    pub text_weak: Option<Hex>,
    /// Selection and anything that's on or current.
    pub accent: Option<Hex>,
    /// Text on top of `accent`.
    pub accent_text: Option<Hex>,
    pub link: Option<Hex>,
    pub warning: Option<Hex>,
    pub error: Option<Hex>,
}

/// Buttons, sliders, checkboxes, drop-downs and other widgets.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Controls {
    pub background: Option<Hex>,
    pub hover: Option<Hex>,
    pub pressed: Option<Hex>,
    pub text: Option<Hex>,
    pub text_hover: Option<Hex>,
    /// Text on a pressed control; `text_hover` when unset.
    pub text_pressed: Option<Hex>,
    pub border: Option<Hex>,
    /// Slider rail. egui draws it as a plain fill with no outline, so on a
    /// skin where `surface` is the page colour it needs its own colour.
    pub track: Option<Hex>,
    /// Padding inside text inputs, `[across, down]` in px; 10 by 5, a button's, when unset.
    pub input_padding: Option<[f32; 2]>,
    /// Least height of a text input in px; 24, a button's, when unset.
    pub input_height: Option<f32>,
    /// Padding inside buttons and the controls drawn like them (drop-downs,
    /// drag values, selectable labels), `[across, down]` in px; 10 by 5, the title
    /// bar's, when unset. `[4, 1]` is egui's.
    pub button_padding: Option<[f32; 2]>,
}

/// The desktop bar, and the menus and popups that share its corners.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BarSkin {
    /// Corner rounding of the bar's islands and of the desktop's menus, in px; `0` is square.
    /// The compositor's `[gaps] radius` when unset.
    pub corner_radius: Option<u8>,
}

/// The app's own window frame: its title bar, edge and corners.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct WindowSkin {
    pub title_bar: Option<Hex>,
    pub title_text: Option<Hex>,
    pub border: Option<Hex>,
    /// Corner rounding of the whole window; 15 px (borrowed from GNOME) when unset.
    pub corner_radius: Option<u8>,
    /// Minimise, maximise and close: skinned apart from `[controls]`.
    #[serde(default)]
    pub controls: WindowControls,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct WindowControls {
    pub icon: Option<Hex>,
    pub icon_hover: Option<Hex>,
    pub hover: Option<Hex>,
    pub pressed: Option<Hex>,
    pub close_hover: Option<Hex>,
    pub close_icon_hover: Option<Hex>,
}

/// A colour written as `#RRGGBB` or `#RRGGBBAA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hex(pub Color32);

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        parse_hex(&s).map(Hex).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "invalid colour {s:?}, expected #RRGGBB or #RRGGBBAA"
            ))
        })
    }
}

fn parse_hex(s: &str) -> Option<Color32> {
    let hex = s.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    match hex.len() {
        6 => Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(
            byte(0)?,
            byte(2)?,
            byte(4)?,
            byte(6)?,
        )),
        _ => None,
    }
}

impl Skin {
    pub fn default_skin() -> Self {
        Self {
            format: Some(FORMAT),
            name: DEFAULT_SKIN.to_string(),
            author: None,
            base: None,
            corner_radius: None,
            shadows: None,
            monochrome: None,
            colors: Colors::default(),
            controls: Controls::default(),
            window: WindowSkin::default(),
            bar: BarSkin::default(),
            dark: None,
            app: toml::Table::new(),
            path: None,
            warnings: Vec::new(),
        }
    }

    /// Whether this skin follows the desktop's light/dark setting, as
    /// Default and a skin with a `[dark]` section do; any other fixes its `base`.
    pub fn follows_desktop(&self) -> bool {
        self.base.is_none() || self.dark.is_some()
    }

    /// The colour sections for a dark or light desktop: the `[dark]` section's
    /// where there is one and `dark` is true, else the top-level ones.
    fn face(&self, dark: bool) -> (&Colors, &Controls, &WindowSkin) {
        match self.dark.as_ref().filter(|_| dark) {
            Some(d) => (
                d.colors.as_ref().unwrap_or(&self.colors),
                d.controls.as_ref().unwrap_or(&self.controls),
                d.window.as_ref().unwrap_or(&self.window),
            ),
            None => (&self.colors, &self.controls, &self.window),
        }
    }

    /// Parses a skin. Keys in the shared sections that this build doesn't
    /// know are listed in `warnings` rather than rejected.
    pub fn parse(toml_text: &str) -> Result<Self, String> {
        let table: toml::Table = toml::from_str(toml_text).map_err(|e| e.to_string())?;
        if !table.contains_key("format") {
            return Err(format!(
                "written in the old skin format; add `format = {FORMAT}` and update it as described in Patina's docs/skinning.md"
            ));
        }
        let (mut skin, ignored): (Skin, _) = deserialize(toml::Value::Table(table), "")?;
        skin.warnings.extend(ignored);
        match skin.format {
            Some(f) if f > FORMAT => skin.warnings.push(format!(
                "written for skin format {f}; this build reads format {FORMAT}, so newer parts are left out"
            )),
            _ => {}
        }
        Ok(skin)
    }

    /// The app's own `[app.<name>]` section, and warnings for keys `T`
    /// doesn't know. A missing section is `T::default()`; a bad value is an
    /// error.
    pub fn app_section<T: DeserializeOwned + Default>(
        &self,
        name: &str,
    ) -> Result<(T, Vec<String>), String> {
        match self.app.get(name) {
            Some(value) => deserialize(value.clone(), &format!("app.{name}.")),
            None => Ok((T::default(), Vec::new())),
        }
    }

    /// Applies the skin to egui. Default follows the desktop; any other
    /// fixes egui's light or dark theme, in both of egui's slots so a desktop switch can't
    /// swap it out.
    pub fn apply(&self, ctx: &egui::Context) {
        crate::dialog::set_input_size(ctx, self.input_size());
        let monochrome = self.monochrome == Some(true);
        ctx.data_mut(|d| d.insert_temp(monochrome_id(), monochrome));
        let spacing = self.spacing();
        if self.dark.is_some() {
            // Light and dark faces in egui's two slots, chosen by the desktop.
            ctx.set_theme(ThemePreference::System);
            for slot in [EguiTheme::Dark, EguiTheme::Light] {
                ctx.set_style_of(
                    slot,
                    egui::Style {
                        visuals: self.visuals(slot.default_visuals()),
                        spacing: spacing.clone(),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        let Some(base) = self.base else {
            ctx.set_theme(ThemePreference::System);
            for slot in [EguiTheme::Dark, EguiTheme::Light] {
                ctx.set_style_of(
                    slot,
                    egui::Style {
                        visuals: {
                            let mut v = slot.default_visuals();
                            steady_visuals(&mut v);
                            v
                        },
                        spacing: spacing.clone(),
                        ..Default::default()
                    },
                );
            }
            return;
        };
        let theme = match base {
            Base::Dark => EguiTheme::Dark,
            Base::Light => EguiTheme::Light,
        };
        let visuals = self.visuals(theme.default_visuals());
        ctx.set_theme(theme);
        for slot in [EguiTheme::Dark, EguiTheme::Light] {
            ctx.set_style_of(
                slot,
                egui::Style {
                    visuals: visuals.clone(),
                    spacing: spacing.clone(),
                    ..Default::default()
                },
            );
        }
    }

    /// egui's spacing with the skin's button padding: `[controls] button_padding`,
    /// held to 0 to 24 px, else a title bar button's (ADR-0035).
    pub fn spacing(&self) -> egui::Spacing {
        let [x, y] = self.controls.button_padding.unwrap_or({
            let d = crate::dialog::BUTTON_PADDING;
            [d.x, d.y]
        });
        egui::Spacing {
            button_padding: egui::vec2(
                x.clamp(0.0, crate::dialog::InputSize::MAX_PADDING),
                y.clamp(0.0, crate::dialog::InputSize::MAX_PADDING),
            ),
            ..Default::default()
        }
    }

    /// How big the skin makes text inputs: `[controls] input_padding` and
    /// `input_height` over a button's size, held to sane limits.
    pub fn input_size(&self) -> crate::dialog::InputSize {
        let d = crate::dialog::InputSize::default();
        crate::dialog::InputSize {
            padding: self
                .controls
                .input_padding
                .map_or(d.padding, |[x, y]| egui::vec2(x, y)),
            height: self.controls.input_height.unwrap_or(d.height),
        }
        .clamped()
    }

    /// `base` (egui's visuals for this skin's `base`) with the skin's
    /// colours, rounding and shadows applied. Anything unset keeps `base`'s.
    /// A skin with a `[dark]` section uses it when `base` is dark.
    pub fn visuals(&self, mut v: egui::Visuals) -> egui::Visuals {
        let (c, k, _) = self.face(v.dark_mode);
        let get = |h: Option<Hex>| h.map(|h| h.0);

        if let Some(bg) = get(c.background) {
            v.panel_fill = bg;
            v.window_fill = bg;
            v.widgets.noninteractive.bg_fill = bg;
            v.widgets.noninteractive.weak_bg_fill = bg;
        }
        if let Some(surface) = get(c.surface) {
            v.extreme_bg_color = surface;
            v.text_edit_bg_color = Some(surface);
            v.code_bg_color = surface;
            // Slider and checkbox tracks: inset, so they stand out from
            // button-coloured backgrounds.
            v.widgets.inactive.bg_fill = surface;
        }
        if let Some(alt) = get(c.surface_alt) {
            v.faint_bg_color = alt;
        }
        if let Some(border) = get(c.border) {
            v.window_stroke.color = border;
            v.widgets.noninteractive.bg_stroke.color = border;
        }
        if let Some(border) = get(k.border).or(get(c.border)) {
            v.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
            v.widgets.hovered.bg_stroke.color = border;
            v.widgets.active.bg_stroke.color = border;
            v.widgets.open.bg_stroke.color = border;
        }
        if let Some(text) = get(c.text) {
            v.widgets.noninteractive.fg_stroke.color = text;
        }
        if let Some(text) = get(k.text).or(get(c.text)) {
            v.widgets.inactive.fg_stroke.color = text;
            v.widgets.open.fg_stroke.color = text;
        }
        if let Some(strong) = get(k.text_hover).or(get(c.text_strong)) {
            v.widgets.hovered.fg_stroke.color = strong;
            v.widgets.active.fg_stroke.color = strong;
        }
        if let Some(pressed) = get(k.text_pressed) {
            v.widgets.active.fg_stroke.color = pressed;
        }
        if let Some(weak) = get(c.text_weak) {
            v.weak_text_color = Some(weak);
        }
        if let Some(accent) = get(c.accent) {
            v.selection.bg_fill = accent;
        }
        if let Some(accent_text) = get(c.accent_text) {
            v.selection.stroke.color = accent_text;
        }
        // egui paints buttons with `weak_bg_fill` and slider/checkbox tracks
        // with `bg_fill` (set from `surface` above for idle controls).
        for (fill, widget, track) in [
            (get(k.background), &mut v.widgets.inactive, false),
            (get(k.hover), &mut v.widgets.hovered, true),
            (get(k.pressed), &mut v.widgets.active, true),
            (get(k.background), &mut v.widgets.open, true),
        ] {
            if let Some(fill) = fill {
                widget.weak_bg_fill = fill;
                if track || get(c.surface).is_none() {
                    widget.bg_fill = fill;
                }
            }
        }
        if let Some(track) = get(k.track) {
            v.widgets.inactive.bg_fill = track;
        }
        if let Some(link) = get(c.link) {
            v.hyperlink_color = link;
        }
        if let Some(warning) = get(c.warning) {
            v.warn_fg_color = warning;
        }
        if let Some(error) = get(c.error) {
            v.error_fg_color = error;
        }

        if let Some(r) = self.corner_radius {
            let radius = CornerRadius::same(r);
            v.window_corner_radius = radius;
            v.menu_corner_radius = radius;
            for w in [
                &mut v.widgets.noninteractive,
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = radius;
            }
        }
        if self.shadows == Some(false) {
            v.window_shadow = Shadow::NONE;
            v.popup_shadow = Shadow::NONE;
        }
        steady_visuals(&mut v);
        v
    }

    /// The window frame's colours: the `[window]` section over the frame
    /// drawn in `v` (from [`FrameStyle::from_visuals`]), so window controls
    /// fall back to the `[controls]` colours applied to `v`. Call with the
    /// active visuals each frame, as Default's change with the desktop.
    pub fn frame_style(&self, v: &egui::Visuals) -> FrameStyle {
        let (_, _, w) = self.face(v.dark_mode);
        let wc = &w.controls;
        let base = FrameStyle::from_visuals(v);
        let or = |h: Option<Hex>, fallback: Color32| h.map(|h| h.0).unwrap_or(fallback);
        FrameStyle {
            title_bar: or(w.title_bar, base.title_bar),
            title_text: or(w.title_text, base.title_text),
            border: or(w.border, base.border),
            radius: w
                .corner_radius
                .or(self.corner_radius)
                .unwrap_or(WINDOW_RADIUS),
            controls: crate::frame::WindowControlColors {
                icon: or(wc.icon, base.controls.icon),
                icon_hover: or(wc.icon_hover, base.controls.icon_hover),
                hover: or(wc.hover, base.controls.hover),
                pressed: or(wc.pressed, base.controls.pressed),
                close_hover: or(wc.close_hover, base.controls.close_hover),
                close_icon_hover: or(wc.close_icon_hover, base.controls.close_icon_hover),
                ..base.controls
            },
        }
    }
}

/// Deserializes `value`, listing keys `T` doesn't know (prefixed with
/// `prefix`) instead of failing on them.
fn deserialize<T: DeserializeOwned>(
    value: toml::Value,
    prefix: &str,
) -> Result<(T, Vec<String>), String> {
    let mut ignored = Vec::new();
    let out = serde_ignored::deserialize(value, |path| {
        ignored.push(format!("unknown key `{prefix}{path}` ignored"))
    })
    .map_err(|e| e.to_string())?;
    Ok((out, ignored))
}

/// The app's own skins folder, `~/.config/<app>/skins`, next to its config.
/// Pass the name of the app's config folder (`"notebook"`, `"unamp"`). Load
/// from it, and point the skin menu's Copy and Open at it (ADR-0011).
pub fn app_dir(app: &str) -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join(app).join("skins"))
}

/// The folder every app used to share, `~/.config/patina/skins`.
#[deprecated(
    since = "0.1.7",
    note = "each app keeps its own skins: use `app_dir` (ADR-0011)"
)]
pub fn shared_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("patina").join("skins"))
}

/// An add-on file: an app's sections for one skin.
#[derive(Deserialize)]
struct AddOn {
    /// The name of the skin it's laid over.
    skin: String,
    #[serde(default)]
    app: toml::Table,
}

/// Lays an app's add-ons over the skins they name, so it can colour its own
/// parts in skins it doesn't own, such as Patina's built-ins (ADR-0049). Each
/// is (file name, contents), as in [`BUILT_IN`]: `skin = "<name>"`, then
/// `[app.<name>]` sections as a skin has them. Call it after [`load_all`];
/// [`Skin::app_section`] then finds them.
///
/// An add-on only adds: a section the skin has already is kept whole, so a
/// user's skin has the last word. The shared sections can't be changed, since
/// they mean the same in every app. Returns problems to show, as [`load_all`]
/// does.
///
/// ```
/// # use patina::skin::{self, Hex};
/// const ADD_ONS: &[(&str, &str)] = &[(
///     "everforest-dark.toml", // include_str!("../skins/everforest-dark.toml")
///     r##"
///         skin = "Everforest Dark"
///         [app.gauge]
///         needle = "#E69875"
///     "##,
/// )];
/// #[derive(Default, serde::Deserialize)]
/// struct Gauge {
///     needle: Option<Hex>,
/// }
/// let (mut skins, mut errors) = skin::load_all(skin::BUILT_IN, &[]);
/// errors.extend(skin::add_ons(&mut skins, ADD_ONS));
/// assert!(errors.is_empty());
/// let skin = skins.iter().find(|s| s.name == "Everforest Dark").unwrap();
/// let (gauge, _) = skin.app_section::<Gauge>("gauge").unwrap();
/// assert!(gauge.needle.is_some());
/// ```
pub fn add_ons(skins: &mut [Skin], add_ons: &[(&str, &str)]) -> Vec<String> {
    let mut errors = Vec::new();
    for (file, text) in add_ons {
        let parsed = toml::from_str(text)
            .map_err(|e| e.to_string())
            .and_then(|table| deserialize::<AddOn>(toml::Value::Table(table), ""));
        let (add_on, ignored) = match parsed {
            Ok(parsed) => parsed,
            Err(e) => {
                errors.push(format!("add-on {file}: {e}"));
                continue;
            }
        };
        errors.extend(ignored.iter().map(|w| format!("add-on {file}: {w}")));
        let Some(skin) = skins.iter_mut().find(|s| s.name == add_on.skin) else {
            errors.push(format!("add-on {file}: no skin called {:?}", add_on.skin));
            continue;
        };
        for (name, section) in add_on.app {
            skin.app.entry(name).or_insert(section);
        }
    }
    errors
}

/// What `export_built_ins` did, by file name.
#[derive(Debug, Default, PartialEq)]
pub struct Export {
    pub copied: Vec<String>,
    /// Already present; left untouched so edits survive.
    pub skipped: Vec<String>,
}

/// Writes `built_ins` into `dir` so they can be edited there. Never
/// overwrites: an existing file of the same name is kept as is.
pub fn export_built_ins(dir: &Path, built_ins: &[(&str, &str)]) -> Result<Export, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut export = Export::default();
    for (file, text) in built_ins {
        let target = dir.join(file);
        if target.exists() {
            export.skipped.push(file.to_string());
            continue;
        }
        std::fs::write(&target, text).map_err(|e| format!("{}: {e}", target.display()))?;
        export.copied.push(file.to_string());
    }
    Ok(export)
}

/// Default, the built-ins, then the skins in `dirs`, in order, sorted by
/// name. A later skin with an earlier one's name replaces it, so a user's
/// copy replaces a built-in. Returns the skins, and load errors and
/// warnings to show the user.
pub fn load_all(built_ins: &[(&str, &str)], dirs: &[PathBuf]) -> (Vec<Skin>, Vec<String>) {
    let mut skins = vec![Skin::default_skin()];
    let mut errors = Vec::new();
    let add = |skins: &mut Vec<Skin>, skin: Skin| {
        if skin.name != DEFAULT_SKIN {
            skins.retain(|t| t.name != skin.name);
            skins.push(skin);
        }
    };
    for (file, text) in built_ins {
        match Skin::parse(text) {
            Ok(skin) => {
                errors.extend(
                    skin.warnings
                        .iter()
                        .map(|w| format!("built-in {file}: {w}")),
                );
                add(&mut skins, skin);
            }
            Err(e) => errors.push(format!("built-in {file}: {e}")),
        }
    }
    for dir in dirs {
        let (found, dir_errors) = load_dir(dir);
        errors.extend(dir_errors);
        for skin in found {
            add(&mut skins, skin);
        }
    }
    skins[1..].sort_by_key(|t| t.name.to_lowercase());
    (skins, errors)
}

fn load_dir(dir: &Path) -> (Vec<Skin>, Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (Vec::new(), Vec::new());
    };
    let mut skins = Vec::new();
    let mut errors = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| Skin::parse(&t))
        {
            Ok(mut skin) => {
                errors.extend(skin.warnings.iter().map(|w| format!("{name}: {w}")));
                skin.path = Some(path);
                skins.push(skin);
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    (skins, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("patina-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn built_ins_parse_cleanly_with_distinct_names() {
        let mut names = Vec::new();
        for (file, text) in BUILT_IN {
            let skin = Skin::parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(skin.warnings.is_empty(), "{file}: {:?}", skin.warnings);
            assert!(!names.contains(&skin.name), "{file}: {} twice", skin.name);
            names.push(skin.name);
        }
        assert_eq!(
            names,
            [
                "Dark Orange",
                "Adwaita",
                "Catppuccin Mocha",
                "Ink",
                "Everforest Dark",
                "Rosé Pine Dawn",
                "Steam Classic"
            ]
        );
    }

    #[test]
    fn export_copies_built_ins_once_and_keeps_edits() {
        let dir = temp_dir("export");
        let first = export_built_ins(&dir, BUILT_IN).unwrap();
        let files: Vec<&str> = BUILT_IN.iter().map(|(f, _)| *f).collect();
        assert_eq!(first.copied, files);
        let path = dir.join("dark-orange.toml");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), BUILT_IN[0].1);

        std::fs::write(&path, "edited").unwrap();
        let second = export_built_ins(&dir, BUILT_IN).unwrap();
        assert!(second.copied.is_empty());
        assert_eq!(second.skipped, files);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "edited");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_user_skin_replaces_a_built_in_of_the_same_name() {
        let dir = temp_dir("load");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("mine.toml"),
            "format = 1\nname = \"Dark Orange\"\nbase = \"light\"",
        )
        .unwrap();
        std::fs::write(
            dir.join("broken.toml"),
            "format = 1\nname = \"B\"\n[colors]\ntext = \"green\"",
        )
        .unwrap();
        std::fs::write(dir.join("notes.txt"), "not a skin").unwrap();
        let (skins, errors) = load_all(BUILT_IN, std::slice::from_ref(&dir));
        let names: Vec<&str> = skins.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Default",
                "Adwaita",
                "Catppuccin Mocha",
                "Dark Orange",
                "Everforest Dark",
                "Ink",
                "Rosé Pine Dawn",
                "Steam Classic"
            ]
        );
        let mine = &skins[3];
        assert_eq!(mine.base, Some(Base::Light));
        assert!(mine.path.is_some());
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("broken.toml"), "{errors:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_hex_colours() {
        assert_eq!(
            parse_hex("#4C5844"),
            Some(Color32::from_rgb(0x4C, 0x58, 0x44))
        );
        assert_eq!(
            parse_hex("#00000080"),
            Some(Color32::from_rgba_unmultiplied(0, 0, 0, 0x80))
        );
        assert_eq!(parse_hex("4C5844"), None);
        assert_eq!(parse_hex("#4C58"), None);
        assert_eq!(parse_hex("#GG5844"), None);
    }

    #[test]
    fn built_in_skins_parse_cleanly() {
        for (file, text) in BUILT_IN {
            let skin = Skin::parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(skin.warnings.is_empty(), "{file}: {:?}", skin.warnings);
        }
    }

    #[test]
    fn a_dark_section_follows_the_desktop() {
        let skin = Skin::parse(
            "format = 1\nname = \"Both\"\nbase = \"light\"\n\
             [colors]\nbackground = \"#FFFFFF\"\naccent = \"#0000FF\"\n\
             [window]\ntitle_bar = \"#EEEEEE\"\n\
             [dark.colors]\nbackground = \"#000000\"",
        )
        .unwrap();
        assert!(skin.warnings.is_empty(), "{:?}", skin.warnings);
        assert!(skin.follows_desktop());
        let light = skin.visuals(egui::Visuals::light());
        let dark = skin.visuals(egui::Visuals::dark());
        assert_eq!(light.panel_fill, Color32::WHITE);
        assert_eq!(dark.panel_fill, Color32::BLACK);
        // The dark face's colours replace the whole section: no light accent.
        assert_eq!(
            dark.selection.bg_fill,
            egui::Visuals::dark().selection.bg_fill
        );
        // A section the dark face leaves out is the light face's.
        let frame = skin.frame_style(&dark).title_bar;
        assert_eq!(frame, Color32::from_rgb(0xEE, 0xEE, 0xEE));

        let ctx = egui::Context::default();
        skin.apply(&ctx);
        assert_eq!(ctx.options(|o| o.theme_preference), ThemePreference::System);
        assert_eq!(
            ctx.style_of(EguiTheme::Dark).visuals.panel_fill,
            Color32::BLACK
        );
        assert_eq!(
            ctx.style_of(EguiTheme::Light).visuals.panel_fill,
            Color32::WHITE
        );
    }

    #[test]
    fn unset_colours_keep_egui_defaults() {
        let skin = Skin::parse(
            "format = 1\nname = \"Tiny\"\nbase = \"light\"\n[colors]\naccent = \"#FF0000\"",
        )
        .unwrap();
        let v = skin.visuals(egui::Visuals::light());
        assert_eq!(v.selection.bg_fill, Color32::RED);
        assert_eq!(v.panel_fill, egui::Visuals::light().panel_fill);
    }

    #[test]
    fn window_controls_are_skinned_apart_from_controls() {
        let skin = Skin::parse(
            "format = 1\nname = \"W\"\nbase = \"dark\"\n\
             [controls]\nhover = \"#111111\"\n\
             [window.controls]\nhover = \"#222222\"\nclose_hover = \"#333333\"",
        )
        .unwrap();
        let v = skin.visuals(egui::Visuals::dark());
        assert_eq!(v.widgets.hovered.weak_bg_fill, Color32::from_gray(0x11));
        let frame = skin.frame_style(&v);
        assert_eq!(frame.controls.hover, Color32::from_gray(0x22));
        assert_eq!(frame.controls.close_hover, Color32::from_gray(0x33));
    }

    #[test]
    fn window_controls_fall_back_to_control_colours() {
        let skin = Skin::parse(
            "format = 1\nname = \"W\"\nbase = \"dark\"\n[controls]\nhover = \"#111111\"",
        )
        .unwrap();
        let v = skin.visuals(egui::Visuals::dark());
        assert_eq!(
            skin.frame_style(&v).controls.hover,
            Color32::from_gray(0x11)
        );
    }

    #[test]
    fn unknown_keys_are_warnings_and_other_apps_are_skipped() {
        let skin = Skin::parse(
            "format = 1\nname = \"X\"\n[colors]\nbakground = \"#000000\"\n\
             [app.photograph]\nloupe = \"#FFFFFF\"\n[app.unamp]\nspectrom = []",
        )
        .unwrap();
        assert_eq!(skin.warnings, ["unknown key `colors.bakground` ignored"]);
    }

    #[derive(Debug, Default, Deserialize)]
    struct Mine {
        glow: Option<Hex>,
    }

    #[test]
    fn add_ons_add_an_apps_sections_and_change_nothing_else() {
        let skin = |name: &str, rest: &str| {
            Skin::parse(&format!(
                "format = 1\nname = \"{name}\"\nbase = \"dark\"\n{rest}"
            ))
            .unwrap()
        };
        let mut skins = [
            skin("Plain", "[app.other]\nglow = 1\n"),
            skin("Own", "[app.mine]\nglow = 2\n"),
        ];
        let errors = add_ons(
            &mut skins,
            &[
                ("a.toml", "skin = \"Plain\"\n[app.mine]\nglow = 3\n"),
                ("b.toml", "skin = \"Own\"\n[app.mine]\nglow = 4\ndim = 5\n"),
            ],
        );
        assert_eq!(errors, Vec::<String>::new());
        let glow = |skin: &Skin, app: &str| skin.app[app]["glow"].as_integer();
        assert_eq!(glow(&skins[0], "mine"), Some(3));
        assert_eq!(glow(&skins[0], "other"), Some(1));
        // The skin's own section is kept whole.
        assert_eq!(glow(&skins[1], "mine"), Some(2));
        assert!(skins[1].app["mine"].get("dim").is_none());
    }

    #[test]
    fn mistakes_in_add_ons_are_told_and_the_rest_still_load() {
        let mut skins = [Skin::parse("format = 1\nname = \"Plain\"\nbase = \"dark\"\n").unwrap()];
        let errors = add_ons(
            &mut skins,
            &[
                ("broken.toml", "[oops"),
                ("gone.toml", "skin = \"Gone\"\n"),
                (
                    "shared.toml",
                    "skin = \"Plain\"\n[colors]\ntext = \"#010203\"\n[app.mine]\nglow = 1\n",
                ),
            ],
        );
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].starts_with("add-on broken.toml: "));
        assert_eq!(errors[1], "add-on gone.toml: no skin called \"Gone\"");
        assert_eq!(
            errors[2],
            "add-on shared.toml: unknown key `colors` ignored"
        );
        assert_eq!(skins[0].colors.text, None);
        assert!(skins[0].app.contains_key("mine"));
    }

    #[test]
    fn an_app_reads_its_own_section_with_its_own_warnings() {
        let skin = Skin::parse(
            "format = 1\nname = \"X\"\n[app.mine]\nglow = \"#FF0000\"\nglwo = 1\n[app.other]\nx = 1",
        )
        .unwrap();
        assert!(skin.warnings.is_empty(), "{:?}", skin.warnings);
        let (mine, warnings) = skin.app_section::<Mine>("mine").unwrap();
        assert_eq!(mine.glow, Some(Hex(Color32::RED)));
        assert_eq!(warnings, ["unknown key `app.mine.glwo` ignored"]);
        let (absent, _) = skin.app_section::<Mine>("absent").unwrap();
        assert_eq!(absent.glow, None);
        assert!(
            Skin::parse("format = 1\nname = \"X\"\n[app.mine]\nglow = \"red\"")
                .unwrap()
                .app_section::<Mine>("mine")
                .is_err()
        );
    }

    #[test]
    fn dark_orange_is_photographs_look() {
        let skin = Skin::parse(BUILT_IN[0].1).unwrap();
        let v = skin.visuals(egui::Visuals::dark());
        assert_eq!(v.selection.bg_fill, Color32::from_rgb(0xE9, 0x54, 0x20));
        assert_eq!(v.panel_fill, Color32::from_gray(0x30));
        assert_eq!(v.window_corner_radius, CornerRadius::same(6));
        assert_eq!(skin.frame_style(&v).radius, 15);
    }

    #[test]
    fn bad_values_are_still_errors() {
        let err = Skin::parse("format = 1\nname = \"X\"\n[colors]\ntext = \"green\"").unwrap_err();
        assert!(err.contains("invalid colour"), "{err}");
    }

    #[test]
    fn newer_formats_load_with_a_warning() {
        let skin = Skin::parse("format = 7\nname = \"Future\"\n[hologram]\nglow = 3").unwrap();
        assert!(
            skin.warnings.iter().any(|w| w.contains("format 7")),
            "{:?}",
            skin.warnings
        );
    }

    #[test]
    fn buttons_are_a_title_bar_buttons_size_unless_the_skin_says_otherwise() {
        let size = |skin: &Skin| {
            let ctx = egui::Context::default();
            skin.apply(&ctx);
            ctx.style_of(ctx.theme()).spacing.button_padding
        };
        let plain = Skin::parse("format = 1\nname = \"Plain\"\nbase = \"dark\"").unwrap();
        assert_eq!(size(&plain), crate::dialog::BUTTON_PADDING);
        let own = Skin::parse(
            "format = 1\nname = \"Own\"\nbase = \"dark\"\n[controls]\nbutton_padding = [4, 1]",
        )
        .unwrap();
        assert_eq!(size(&own), egui::vec2(4.0, 1.0));
        let wild = Skin::parse(
            "format = 1\nname = \"Wild\"\nbase = \"dark\"\n[controls]\nbutton_padding = [90, -3]",
        )
        .unwrap();
        assert_eq!(size(&wild), egui::vec2(24.0, 0.0), "held to the limits");
        // The default skin, which follows the desktop, too.
        let system = Skin::parse("format = 1\nname = \"System\"").unwrap();
        assert_eq!(size(&system), crate::dialog::BUTTON_PADDING);
    }

    #[test]
    fn the_old_format_is_rejected_with_directions() {
        let err = Skin::parse("name = \"Old\"\n[player]\ntime = \"#FFFFFF\"").unwrap_err();
        assert!(
            err.contains("old skin format") && err.contains("format = 1"),
            "{err}"
        );
    }
}

/// Keeps hovering a control from resizing it, with its border intact.
/// egui draws an idle `selectable_label` without a frame, so its border
/// takes up nothing, but takes the border's width off its padding. A
/// hovered one gets the frame, border included, back at full padding, so
/// it grew by the border's width and pushed its neighbours along. Here the
/// idle control's padding is given the width back (as `expansion`), and a
/// lit one has none, so every state is one size whatever its border: a
/// skin may stroke all its controls, even in high contrast.
/// The tree and the title bar use it; apps call it for lists of
/// `selectable_label`s of their own, such as a sidebar.
pub fn steady_controls(ui: &mut egui::Ui) {
    steady_visuals(ui.visuals_mut());
}

fn monochrome_id() -> egui::Id {
    egui::Id::new("patina::skin::monochrome")
}

/// Whether the applied skin is `monochrome`: Patina's own components then
/// draw code in the text colour and outline big buttons instead of filling
/// them, so a page stays white on an e-ink display.
pub fn monochrome(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(monochrome_id()).unwrap_or(false))
}

/// [`steady_controls`] on visuals; [`Skin::apply`] does it for every control.
pub fn steady_visuals(v: &mut egui::Visuals) {
    let w = &mut v.widgets;
    w.inactive.expansion = w.inactive.bg_stroke.width;
    for state in [&mut w.hovered, &mut w.active, &mut w.open] {
        state.expansion = 0.0;
    }
}

#[cfg(test)]
mod steady_tests {
    use super::*;

    /// The size of a `selectable_label` idle, then with the pointer on it.
    fn sizes(width: f32, steady: bool) -> ((egui::Vec2, egui::Pos2), (egui::Vec2, egui::Pos2)) {
        let ctx = egui::Context::default();
        let size = std::cell::Cell::new((egui::Vec2::ZERO, egui::Pos2::ZERO));
        let run = |pointer: Option<egui::Pos2>| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 300.0),
                )),
                ..Default::default()
            };
            input.events.push(match pointer {
                Some(p) => egui::Event::PointerMoved(p),
                None => egui::Event::PointerGone,
            });
            let out = ctx.run_ui(input, |ui| {
                ui.visuals_mut().widgets.inactive.bg_stroke =
                    egui::Stroke::new(width, egui::Color32::RED);
                ui.visuals_mut().widgets.hovered.bg_stroke =
                    egui::Stroke::new(width, egui::Color32::RED);
                ui.visuals_mut().widgets.active.bg_stroke =
                    egui::Stroke::new(width, egui::Color32::RED);
                if steady {
                    steady_controls(ui);
                }
                size.set((
                    ui.selectable_label(false, "Folder").rect.size(),
                    egui::Pos2::ZERO,
                ));
            });
            // Where the text was drawn.
            let text = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) => Some(t.pos),
                    _ => None,
                })
                .unwrap();
            size.set((size.get().0, text));
        };
        for _ in 0..3 {
            run(None);
        }
        let idle = size.get();
        for _ in 0..3 {
            run(Some(egui::pos2(12.0, 12.0)));
        }
        (idle, size.get())
    }

    #[test]
    fn hovering_a_stroked_control_does_not_resize_it() {
        let (idle, hovered) = sizes(1.0, false);
        assert_ne!(
            idle, hovered,
            "egui alone resizes; the test would prove nothing"
        );
        for width in [1.0, 2.0] {
            let (idle, hovered) = sizes(width, true);
            assert_eq!(idle, hovered, "border {width}");
        }
    }
}

/// WCAG relative luminance of an opaque colour.
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) fn luminance(c: Color32) -> f32 {
    let f = |u: u8| {
        let s = u as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// WCAG contrast ratio between two opaque colours, 1 to 21.
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) fn ratio(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Black or white, whichever reads better on `bg`.
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) fn readable_on(bg: Color32) -> Color32 {
    if ratio(Color32::BLACK, bg) >= ratio(Color32::WHITE, bg) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

#[cfg(test)]
mod contrast {
    //! Every built-in skin, in each face it has, keeps its text readable: WCAG AA,
    //! 4.5:1 for text and 3:1 for dim text and icons. Default is egui's own and
    //! isn't held to it.
    use super::*;

    /// `over`, premultiplied and maybe translucent, painted on opaque `under`.
    fn blend(over: Color32, under: Color32) -> Color32 {
        let a = over.a() as f32 / 255.0;
        let mix = |o: u8, u: u8| (o as f32 + u as f32 * (1.0 - a)).round().min(255.0) as u8;
        Color32::from_rgb(
            mix(over.r(), under.r()),
            mix(over.g(), under.g()),
            mix(over.b(), under.b()),
        )
    }

    #[test]
    fn built_in_skins_keep_their_text_readable() {
        let mut failures = Vec::new();
        for (file, text) in BUILT_IN {
            let skin = Skin::parse(text).unwrap();
            let bases = if skin.dark.is_some() {
                vec![egui::Visuals::light(), egui::Visuals::dark()]
            } else if skin.base == Some(Base::Light) {
                vec![egui::Visuals::light()]
            } else {
                vec![egui::Visuals::dark()]
            };
            for base in bases {
                let v = skin.visuals(base);
                let f = skin.frame_style(&v);
                let w = &v.widgets;
                let face = if v.dark_mode { "dark" } else { "light" };
                // Search matches in the markdown editor are the accent at 20%.
                let tint = v.selection.bg_fill.gamma_multiply(0.2);
                let mark = blend(tint, v.extreme_bg_color);
                let mark_on_panel = blend(tint, v.panel_fill);
                for (what, fg, bg, least) in [
                    ("text", v.text_color(), v.panel_fill, 4.5),
                    ("text in a field", v.text_color(), v.extreme_bg_color, 4.5),
                    (
                        "text on a striped row",
                        v.text_color(),
                        v.faint_bg_color,
                        4.5,
                    ),
                    ("code", v.text_color(), v.code_bg_color, 4.5),
                    (
                        "selected text",
                        v.selection.stroke.color,
                        v.selection.bg_fill,
                        4.5,
                    ),
                    ("text on a search match", v.text_color(), mark, 4.5),
                    (
                        "text on a search match on a panel",
                        v.text_color(),
                        mark_on_panel,
                        4.5,
                    ),
                    (
                        "a button",
                        w.inactive.fg_stroke.color,
                        w.inactive.weak_bg_fill,
                        4.5,
                    ),
                    (
                        "a hovered button",
                        w.hovered.fg_stroke.color,
                        w.hovered.weak_bg_fill,
                        4.5,
                    ),
                    (
                        "a pressed button",
                        w.active.fg_stroke.color,
                        w.active.weak_bg_fill,
                        4.5,
                    ),
                    ("a link", v.hyperlink_color, v.panel_fill, 4.5),
                    ("a warning", v.warn_fg_color, v.panel_fill, 4.5),
                    ("an error", v.error_fg_color, v.panel_fill, 4.5),
                    ("the title", f.title_text, f.title_bar, 4.5),
                    ("dim text", v.weak_text_color(), v.panel_fill, 3.0),
                    ("a window button", f.controls.icon, f.title_bar, 3.0),
                    (
                        "a hovered window button",
                        f.controls.icon_hover,
                        f.controls.hover,
                        3.0,
                    ),
                    (
                        "a hovered close button",
                        f.controls.close_icon_hover,
                        f.controls.close_hover,
                        3.0,
                    ),
                ] {
                    let r = ratio(fg, bg);
                    if r < least {
                        failures.push(format!(
                            "{file} ({face}): {what} is {r:.2}:1, under {least}:1"
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
