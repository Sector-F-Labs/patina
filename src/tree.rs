//! A sidebar folder tree: a collapsible tree under a root folder whose
//! subfolders are listed on worker threads the first time a folder is
//! expanded, so a slow or hung network share never blocks the UI. Moved from
//! UnAmp (its ADR-0014).
//!
//! Call [`FolderTree::poll`] once a frame and [`FolderTree::show`] where the
//! tree goes; `show` returns the folder the user clicked. With
//! [`FolderTree::files`] on, each folder lists its files after its
//! subfolders, and `show` returns a clicked file too (ADR-0029). With
//! [`FolderTree::hidden`] on, names starting with a dot are listed too, dimmed
//! (ADR-0042).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use egui::collapsing_header::CollapsingState;

/// A folder's entry in the tree.
#[derive(Clone)]
struct Item {
    path: PathBuf,
    name: String,
    folder: bool,
    /// Its name starts with a dot: drawn dimmed.
    hidden: bool,
}

/// A folder's entry as a [`Lister`] reports it.
pub struct Entry {
    pub name: String,
    pub folder: bool,
}

/// Lists a folder somewhere other than this machine's disk (ADR-0030): its
/// entries in any order. The tree skips hidden ones unless
/// [`FolderTree::hidden`] is on, drops files unless [`FolderTree::files`] is on, and sorts. It runs on a worker thread.
pub type Lister = Arc<dyn Fn(&Path) -> Result<Vec<Entry>, String> + Send + Sync>;

enum Children {
    Loading,
    Loaded(Vec<Item>),
    Failed(String),
}

struct Listing {
    path: PathBuf,
    result: Result<Vec<Item>, String>,
}

/// A key's worth of moving the keyboard through a tree ([`FolderTree::navigate`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// The next row (the next match, while filtering).
    Down,
    Up,
    Top,
    Bottom,
    /// Opens a folder, or goes into one that's open; on a file, opens it.
    Open,
    /// Closes a folder, or goes to the folder around a file or a closed one.
    Close,
    /// Opens or closes a folder; opens a file (it comes back from `show`, as a click does).
    Activate,
}

/// What an app puts in a row's right-click menu ([`FolderTree::show_with_menu`]): the row's
/// path and whether it's a folder. Right-clicking the space below the rows gives the root.
pub type RowMenu<'a> = &'a mut dyn FnMut(&mut egui::Ui, &Path, bool);

/// What drawing the rows gives: the row clicked, and the app's menu to put on each.
struct Drawn<'m> {
    clicked: Option<PathBuf>,
    menu: Option<RowMenu<'m>>,
}

impl Drawn<'_> {
    fn menu(&mut self, resp: &egui::Response, path: &Path, folder: bool) {
        if let Some(menu) = self.menu.as_mut() {
            crate::menu::context(resp, |ui| menu(ui, path, folder));
        }
    }
}

/// A row as drawn, for the keyboard to move through.
struct Row {
    path: PathBuf,
    /// A folder (even one with nothing in it) and not a file.
    dir: bool,
    /// The folder's open or closed state, in egui's memory, if it has anything to open.
    folder: Option<egui::Id>,
}

pub struct FolderTree {
    root: PathBuf,
    root_label: String,
    children: HashMap<PathBuf, Children>,
    tx: mpsc::Sender<Listing>,
    rx: mpsc::Receiver<Listing>,
    /// Folder whose ancestors should be opened (and which should be
    /// scrolled into view) once the tree has loaded far enough to show it.
    reveal: Option<PathBuf>,
    /// Lists files as well as folders.
    files: bool,
    /// Lists names starting with a dot too, `.git` aside.
    hidden: bool,
    /// Where folders are listed from; this machine's disk if none.
    lister: Option<Lister>,
    /// What the filter box holds: only names containing it are shown.
    filter: String,
    /// The filter's match the keyboard is on, from the top.
    cursor: usize,
    /// Enter was pressed in the filter box: open the match under the cursor.
    open_cursor: bool,
    /// The cursor moved: scroll it into view.
    cursor_moved: bool,
    /// What the keyboard asked for, done as the rows are drawn next.
    nav: Option<Nav>,
    /// The row the keyboard is on, and whether to show it.
    kb: Option<PathBuf>,
    kb_shown: bool,
    kb_scroll: bool,
    /// The rows drawn this frame, in order.
    rows: Vec<Row>,
    /// Folders to open when they're next drawn: ones an app kept from its last run.
    opening: std::collections::HashSet<PathBuf>,
    /// The filter box is to take the keyboard when it's next drawn.
    focus_filter: bool,
    /// The app's shortcut to the filter box, shown in it.
    filter_shortcut: String,
}

/// Folders listed at once while a filter looks through the whole tree.
const SCAN_AT_ONCE: usize = 8;

/// How far apart a tree's rows are, in px: a list's rows, as Files' are, not a row
/// of buttons, which are taller by default (ADR-0035).
pub const ROW: f32 = 24.0;
/// Folders a filter doesn't look inside unless they're already listed: build
/// output and installed packages, which would bury what's wanted.
const SCAN_SKIPS: [&str; 2] = ["target", "node_modules"];
/// Most matches a filter lists.
const SHOWN_AT_MOST: usize = 500;
/// How deep a filter looks, so a link back up the tree can't loop.
const SCAN_DEPTH: usize = 16;

impl FolderTree {
    pub fn new(root: PathBuf, root_label: String) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            root,
            root_label,
            children: HashMap::new(),
            tx,
            rx,
            reveal: None,
            files: false,
            hidden: false,
            lister: None,
            filter: String::new(),
            cursor: 0,
            open_cursor: false,
            cursor_moved: false,
            nav: None,
            kb: None,
            kb_shown: false,
            kb_scroll: false,
            rows: Vec::new(),
            opening: Default::default(),
            focus_filter: false,
            filter_shortcut: String::new(),
        }
    }

    /// Lists each folder's files after its subfolders, for a project or
    /// notes sidebar; `show` then returns clicked files too.
    pub fn files(mut self, on: bool) -> Self {
        self.files = on;
        self
    }

    /// Lists files and folders whose names start with a dot, dimmed, as a project needs
    /// (`.gitignore`, `.github`); `.git` itself stays out (ADR-0042). Off by default.
    pub fn hidden(mut self, on: bool) -> Self {
        self.hidden = on;
        self
    }

    /// Moves the keyboard through the rows, at the next [`Self::show`] (a vim user's `j`, `k`,
    /// `l`, `h` and Enter). While a filter is on it moves through the matches instead.
    pub fn navigate(&mut self, nav: Nav) {
        self.nav = Some(nav);
    }

    /// Whether the row the keyboard is on is drawn selected: on while the keyboard is the
    /// tree's, off when it's elsewhere.
    pub fn set_keyboard(&mut self, on: bool) {
        self.kb_shown = on;
    }

    /// Lists folders with `lister` instead of reading this machine's disk,
    /// for a project that lives on another one (ADR-0030).
    pub fn lister(mut self, lister: Lister) -> Self {
        self.lister = Some(lister);
        self
    }

    /// Gives the filter box the keyboard when it's next drawn, for an app's shortcut to it.
    pub fn focus_filter(&mut self) {
        self.focus_filter = true;
    }

    /// The app's shortcut to the filter box (as `Context::format_shortcut` writes it), shown
    /// greyed at the box's right while it's empty; empty for none.
    pub fn set_filter_shortcut(&mut self, shortcut: impl Into<String>) {
        self.filter_shortcut = shortcut.into();
    }

    /// Whether the filter box has the keyboard.
    pub fn filter_focused(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.has_focus(egui::Id::new("folder_tree_filter")))
    }

    /// A box for the filter, to go above [`Self::show`]: as it's typed in, the
    /// tree gives way to a flat list of the files (and folders) whose names contain it,
    /// however they're written (`how it works` finds `HOW-IT-WORKS.md`), each with its folder. Folders not yet
    /// listed are listed to look inside them. Escape empties it. Whether the
    /// text changed.
    pub fn filter_box(&mut self, ui: &mut egui::Ui) -> bool {
        use egui::{Key, Modifiers};
        let id = egui::Id::new("folder_tree_filter");
        let mut changed = false;
        // Keys that move through the matches, taken before the box sees them.
        if ui.memory(|m| m.has_focus(id)) && !self.filter.trim().is_empty() {
            let step = ui.input_mut(|i| {
                let down = i.consume_key(Modifiers::CTRL, Key::N)
                    || i.consume_key(Modifiers::NONE, Key::ArrowDown);
                let up = i.consume_key(Modifiers::CTRL, Key::P)
                    || i.consume_key(Modifiers::NONE, Key::ArrowUp);
                i64::from(down) - i64::from(up)
            });
            if step != 0 {
                self.cursor = self.cursor.saturating_add_signed(step as isize);
                self.cursor_moved = true;
            }
        }
        let edit = crate::dialog::text_edit(ui, &mut self.filter)
            .id(id)
            .hint_text(crate::fl!("tree-filter-hint"))
            .desired_width(f32::INFINITY);
        let resp = ui.add(edit);
        crate::dialog::shortcut_hint(ui, &resp, self.filter.is_empty(), &self.filter_shortcut);
        if std::mem::take(&mut self.focus_filter) {
            resp.request_focus();
        }
        if resp.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.filter.clear();
            changed = true;
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.open_cursor = true;
            // Back in the box, to go on typing.
            resp.request_focus();
        }
        if resp.changed() || changed {
            self.cursor = 0;
            changed = true;
        }
        changed
    }

    /// Sets the filter, as typing in [`Self::filter_box`] does.
    pub fn set_filter(&mut self, filter: &str) {
        self.filter = filter.to_string();
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn root_label(&self) -> &str {
        &self.root_label
    }

    /// Re-roots the tree. Listings already loaded are kept.
    pub fn set_root(&mut self, root: PathBuf, label: String) {
        self.root = root;
        self.root_label = label;
    }

    /// Opens `path` and the folders leading to it, and scrolls it into view.
    pub fn reveal(&mut self, path: &Path) {
        self.reveal = path.starts_with(&self.root).then(|| path.to_path_buf());
    }

    /// The folders under the root that are open, as last drawn, and those given to
    /// [`Self::open_folders`] that haven't been drawn yet: for an app to keep, and give
    /// [`Self::open_folders`] next run. While a filter is on the rows are its matches, so ask
    /// only when [`Self::filter`] is empty.
    pub fn opened(&self, ctx: &egui::Context) -> Vec<PathBuf> {
        let mut opened: Vec<PathBuf> = self
            .rows
            .iter()
            .filter(|r| r.path != self.root)
            .filter(|r| {
                r.folder.is_some_and(|id| {
                    CollapsingState::load_with_default_open(ctx, id, false).is_open()
                })
            })
            .map(|r| r.path.clone())
            .collect();
        let mut waiting: Vec<PathBuf> = self.opening.iter().cloned().collect();
        waiting.sort();
        opened.extend(waiting);
        opened
    }

    /// Opens these folders as they're drawn, each once its parent is open: what
    /// [`Self::opened`] gave in an earlier run.
    pub fn open_folders(&mut self, folders: impl IntoIterator<Item = PathBuf>) {
        self.opening.extend(folders);
    }

    /// Forgets `path`'s listing so it's read again next time it's shown.
    pub fn refresh(&mut self, path: &Path) {
        if !matches!(self.children.get(path), Some(Children::Loading)) {
            self.children.remove(path);
        }
    }

    /// Lists `path` again on a worker thread if it's listed, keeping its rows
    /// shown until the new listing comes: for a folder another program changed,
    /// so the tree doesn't flash a spinner.
    pub fn relist(&mut self, path: &Path, ctx: &egui::Context) {
        if matches!(self.children.get(path), Some(Children::Loaded(_))) {
            self.spawn_listing(path, ctx);
        }
    }

    /// The folders whose listings the tree holds: the ones an app could watch
    /// for [`Self::relist`].
    pub fn listed(&self) -> impl Iterator<Item = &Path> {
        self.children
            .iter()
            .filter(|(_, c)| matches!(c, Children::Loaded(_)))
            .map(|(p, _)| p.as_path())
    }

    pub fn poll(&mut self) {
        while let Ok(Listing { path, result }) = self.rx.try_recv() {
            let children = match result {
                Ok(list) => Children::Loaded(list),
                Err(e) => Children::Failed(e),
            };
            self.children.insert(path, children);
        }
    }

    fn request(&mut self, path: &Path, ctx: &egui::Context) {
        self.children.insert(path.to_path_buf(), Children::Loading);
        self.spawn_listing(path, ctx);
    }

    fn spawn_listing(&self, path: &Path, ctx: &egui::Context) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let path = path.to_path_buf();
        let (files, hidden) = (self.files, self.hidden);
        let lister = self.lister.clone();
        std::thread::spawn(move || {
            let result = match lister {
                Some(lister) => lister(&path).map(|entries| arrange(&path, entries, files, hidden)),
                None => list(&path, files, hidden),
            };
            let _ = tx.send(Listing { path, result });
            ctx.request_repaint();
        });
    }

    /// Draws the tree; returns a folder, or with [`Self::files`] a file, the
    /// user clicked. `current` is shown selected.
    pub fn show(&mut self, ui: &mut egui::Ui, current: &Path) -> Option<PathBuf> {
        self.show_menu(ui, current, None)
    }

    /// [`Self::show`], with `menu` drawing each row's right-click menu, and the root's in the
    /// space below the rows: for an app to make, rename or remove files there.
    pub fn show_with_menu(
        &mut self,
        ui: &mut egui::Ui,
        current: &Path,
        menu: RowMenu<'_>,
    ) -> Option<PathBuf> {
        self.show_menu(ui, current, Some(menu))
    }

    fn show_menu(
        &mut self,
        ui: &mut egui::Ui,
        current: &Path,
        menu: Option<RowMenu<'_>>,
    ) -> Option<PathBuf> {
        let mut drawn = Drawn {
            clicked: None,
            menu,
        };
        // Hovering a row must not resize it (see `skin::steady_controls`).
        ui.scope(|ui| {
            row_spacing(ui);
            crate::skin::steady_controls(ui);
            self.show_rows(ui, current, &mut drawn)
        });
        if drawn.menu.is_some() {
            let size = ui.available_size().max(egui::Vec2::ZERO);
            if size.x.is_finite() && size.y.is_finite() && size.y > 0.0 {
                let below = ui.allocate_response(size, egui::Sense::click());
                let root = self.root.clone();
                drawn.menu(&below, &root, true);
            }
        }
        drawn.clicked
    }

    fn show_rows(&mut self, ui: &mut egui::Ui, current: &Path, drawn: &mut Drawn<'_>) {
        if !self.filter.trim().is_empty() {
            self.show_filtered(ui, current, drawn);
            return;
        }
        let root = self.root.clone();
        let label = self.root_label.clone();
        self.rows.clear();
        self.node(ui, &root, &label, current, true, drawn);
        self.kb_scroll = false;
        if drawn.clicked.is_none() {
            drawn.clicked = self.apply_nav(ui.ctx(), current);
        }
    }

    /// Does what the keyboard asked, with the rows just drawn. A file to open comes back.
    fn apply_nav(&mut self, ctx: &egui::Context, current: &Path) -> Option<PathBuf> {
        let nav = self.nav.take()?;
        if self.rows.is_empty() {
            return None;
        }
        let at = self
            .kb
            .as_ref()
            .and_then(|p| self.rows.iter().position(|r| &r.path == p))
            .or_else(|| self.rows.iter().position(|r| r.path == current))
            .unwrap_or(0);
        let last = self.rows.len() - 1;
        let is_open = |row: &Row| {
            row.folder
                .is_some_and(|id| CollapsingState::load_with_default_open(ctx, id, false).is_open())
        };
        let set_open = |row: &Row, open: bool| {
            if let Some(id) = row.folder {
                let mut state = CollapsingState::load_with_default_open(ctx, id, false);
                state.set_open(open);
                state.store(ctx);
            }
        };
        let row = &self.rows[at];
        let mut to = at;
        let mut opened = None;
        match nav {
            Nav::Down => to = (at + 1).min(last),
            Nav::Up => to = at.saturating_sub(1),
            Nav::Top => to = 0,
            Nav::Bottom => to = last,
            Nav::Open => {
                if !row.dir {
                    opened = Some(row.path.clone());
                } else if row.folder.is_none() {
                } else if !is_open(row) {
                    set_open(row, true);
                } else {
                    to = (at + 1).min(last);
                }
            }
            Nav::Close => {
                if row.folder.is_some() && is_open(row) && at > 0 {
                    set_open(row, false);
                } else if let Some(parent) = row.path.parent()
                    && let Some(i) = self.rows.iter().position(|r| r.path == parent)
                {
                    to = i;
                }
            }
            Nav::Activate => {
                if row.dir {
                    set_open(row, !is_open(row));
                } else {
                    opened = Some(row.path.clone());
                }
            }
        }
        self.kb = Some(self.rows[to].path.clone());
        self.kb_scroll = true;
        ctx.request_repaint();
        opened
    }

    /// The filter's matches as a flat list: each name with the folder it's
    /// in, dimmed, beside it. Looks in each folder below the root, listing
    /// those not listed yet a few at a time.
    fn show_filtered(&mut self, ui: &mut egui::Ui, _current: &Path, drawn: &mut Drawn<'_>) {
        let query = self.filter.clone();
        let (found, pending) = self.scan(&query, ui.ctx());
        let mut clicked = None;
        let shown = found.len().min(SHOWN_AT_MOST);
        let nav = self.nav.take();
        self.cursor_moved |= nav.is_some();
        match nav {
            Some(Nav::Down) => self.cursor += 1,
            Some(Nav::Up) => self.cursor = self.cursor.saturating_sub(1),
            Some(Nav::Top) => self.cursor = 0,
            Some(Nav::Bottom) => self.cursor = shown,
            Some(Nav::Open | Nav::Activate) => self.open_cursor = true,
            Some(Nav::Close) | None => {}
        }
        self.cursor = self.cursor.min(shown.saturating_sub(1));
        if std::mem::take(&mut self.open_cursor) {
            clicked = found.get(self.cursor).map(|item| item.path.clone());
        }
        for (n, item) in found.iter().take(SHOWN_AT_MOST).enumerate() {
            let dir = item
                .path
                .parent()
                .and_then(|d| d.strip_prefix(&self.root).ok());
            let icon = if item.folder {
                "\u{1F4C1}"
            } else {
                "\u{1F4C4}"
            };
            // The name, and under it the folder it's in, dimmed.
            let resp = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let resp = ui.selectable_label(
                        n == self.cursor,
                        dimmed(format!("{icon} {}", item.name), item.hidden),
                    );
                    if let Some(dir) = dir.filter(|d| !d.as_os_str().is_empty()) {
                        let dir = format!("      {}", dir.display());
                        ui.label(egui::RichText::new(dir).weak().small());
                    }
                    resp
                })
                .inner
                .on_hover_text(item.path.display().to_string());
            if resp.clicked() {
                clicked = Some(item.path.clone());
                self.cursor = n;
            }
            drawn.menu(&resp, &item.path, item.folder);
            if n == self.cursor && std::mem::take(&mut self.cursor_moved) {
                resp.scroll_to_me(None);
            }
        }
        if found.len() > SHOWN_AT_MOST {
            let more = format!(
                "{} more: type more to narrow it",
                found.len() - SHOWN_AT_MOST
            );
            ui.label(egui::RichText::new(more).weak().small());
        }
        if pending {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new(crate::fl!("tree-looking"))
                        .weak()
                        .small(),
                );
            });
        } else if found.is_empty() {
            ui.label(
                egui::RichText::new(crate::fl!("tree-nothing-matches"))
                    .weak()
                    .small(),
            );
        }
        drawn.clicked = clicked;
    }

    /// The entries below the root whose names match `query` ([`fuzzy`]), best
    /// first, from what's listed; whether folders are still to be listed.
    /// Asks for some of those.
    fn scan(&mut self, query: &str, ctx: &egui::Context) -> (Vec<Item>, bool) {
        let mut busy = self
            .children
            .values()
            .filter(|c| matches!(c, Children::Loading))
            .count();
        let mut pending = busy > 0;
        let mut found: Vec<(Rank, Item)> = Vec::new();
        let mut stack = vec![(self.root.clone(), 0)];
        while let Some((dir, depth)) = stack.pop() {
            match self.children.get(&dir) {
                None => {
                    pending = true;
                    if busy < SCAN_AT_ONCE {
                        self.request(&dir, ctx);
                        busy += 1;
                    }
                }
                Some(Children::Loaded(list)) => {
                    for item in list {
                        if let Some(rank) = fuzzy(&item.name, query) {
                            found.push((rank, item.clone()));
                        }
                        let skipped = SCAN_SKIPS.contains(&item.name.as_str())
                            && !self.children.contains_key(&item.path);
                        if item.folder && depth < SCAN_DEPTH && !skipped {
                            stack.push((item.path.clone(), depth + 1));
                        }
                    }
                }
                Some(Children::Loading | Children::Failed(_)) => {}
            }
        }
        found.sort_by_key(|(rank, item)| {
            (
                *rank,
                item.name.len(),
                item.name.to_lowercase(),
                item.path.clone(),
            )
        });
        (found.into_iter().map(|(_, item)| item).collect(), pending)
    }

    fn node(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        name: &str,
        current: &Path,
        is_root: bool,
        drawn: &mut Drawn<'_>,
    ) {
        let id = ui.make_persistent_id(("folder_tree", path));
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, is_root);
        // Opens the folders leading to the revealed one, and that folder
        // itself, so clicking a folder both selects and expands it.
        let revealing = self.reveal.as_deref().is_some_and(|r| r.starts_with(path));
        if revealing && !state.is_open() {
            state.set_open(true);
        }
        if self.opening.remove(path) && !state.is_open() {
            state.set_open(true);
        }
        let is_current = path == current;
        let icon = if is_current { "\u{1F4C2}" } else { "\u{1F4C1}" };
        let label = dimmed(format!("{icon} {name}"), !is_root && name.starts_with('.'));
        let has_children =
            !matches!(self.children.get(path), Some(Children::Loaded(c)) if c.is_empty());
        self.rows.push(Row {
            path: path.to_path_buf(),
            dir: true,
            folder: has_children.then_some(id),
        });
        let here = self.kb_shown && self.kb.as_deref() == Some(path);
        let scroll = here && self.kb_scroll;

        let header = |ui: &mut egui::Ui, drawn: &mut Drawn<'_>| {
            let resp = ui
                .selectable_label(is_current || here, label.clone())
                .on_hover_text(path.display().to_string());
            if resp.clicked() {
                drawn.clicked = Some(path.to_path_buf());
            }
            drawn.menu(&resp, path, true);
            if scroll {
                resp.scroll_to_me(None);
            }
            resp
        };

        // A folder known to have nothing in it gets no expander.
        if matches!(self.children.get(path), Some(Children::Loaded(c)) if c.is_empty()) {
            let resp = ui
                .horizontal(|ui| {
                    ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
                    header(ui, drawn)
                })
                .inner;
            self.finish_reveal(path, &resp);
            return;
        }

        let header_resp = state.show_header(ui, |ui| header(ui, drawn));
        let (_, header_out, _) = header_resp.body(|ui| match self.children.get(path) {
            None => {
                self.request(path, ui.ctx());
                ui.spinner();
            }
            Some(Children::Loading) => {
                ui.spinner();
            }
            Some(Children::Failed(e)) => {
                ui.label(egui::RichText::new(e.as_str()).weak().small());
            }
            Some(Children::Loaded(list)) => {
                for item in list.clone() {
                    if item.folder {
                        self.node(ui, &item.path, &item.name, current, false, drawn);
                    } else {
                        self.file(ui, &item, current, drawn);
                    }
                }
            }
        });
        self.finish_reveal(path, &header_out.inner);
    }

    /// A file: a leaf, lined up with the folders' names.
    fn file(&mut self, ui: &mut egui::Ui, item: &Item, current: &Path, drawn: &mut Drawn<'_>) {
        self.rows.push(Row {
            path: item.path.clone(),
            dir: false,
            folder: None,
        });
        let here = self.kb_shown && self.kb.as_deref() == Some(item.path.as_path());
        let resp = ui
            .horizontal(|ui| {
                ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
                ui.selectable_label(
                    item.path == current || here,
                    dimmed(format!("\u{1F4C4} {}", item.name), item.hidden),
                )
                .on_hover_text(item.path.display().to_string())
            })
            .inner;
        if resp.clicked() {
            drawn.clicked = Some(item.path.clone());
        }
        drawn.menu(&resp, &item.path, false);
        if here && self.kb_scroll {
            resp.scroll_to_me(None);
        }
        self.finish_reveal(&item.path, &resp);
    }

    fn finish_reveal(&mut self, path: &Path, resp: &egui::Response) {
        if self.reveal.as_deref() == Some(path) {
            resp.scroll_to_me(Some(egui::Align::Center));
            self.reveal = None;
        }
    }
}

/// How well a name matches a filter: lower is better.
type Rank = u8;

/// Whether `name` matches `query`, and how well. Case, and whether words are
/// parted by a space, dash, dot or underscore, don't matter, so `how it
/// works` finds `HOW-IT-WORKS.md`. Best: the query's letters run together in
/// the name; then each word of the query somewhere in it, in any order; then
/// the query's letters in order with others between (three or more).
fn fuzzy(name: &str, query: &str) -> Option<Rank> {
    let letters = |s: &str| -> Vec<char> {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let (want, have) = (letters(query), letters(name));
    if want.is_empty() {
        return None;
    }
    if have.windows(want.len()).any(|w| w == want.as_slice()) {
        return Some(0);
    }
    let lower = name.to_lowercase();
    if query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .all(|w| lower.contains(&w.to_lowercase()))
    {
        return Some(1);
    }
    let mut at = have.iter();
    (want.len() >= 3 && want.iter().all(|c| at.any(|h| h == c))).then_some(2)
}

/// Subfolders of `dir`, then with `files` its files, each sorted
/// case-insensitively, hidden ones skipped unless `hidden`.
fn list(dir: &Path, files: bool, hidden: bool) -> Result<Vec<Item>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        _ => e.to_string(),
    })?;
    let entries = entries
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            // d_type avoids a stat per entry; only symlinks need following.
            let folder = match entry.file_type() {
                Ok(ft) if ft.is_symlink() => entry.path().is_dir(),
                Ok(ft) => ft.is_dir(),
                Err(_) => false,
            };
            Entry { name, folder }
        })
        .collect();
    Ok(arrange(dir, entries, files, hidden))
}

/// What a tree shows of `entries`: hidden ones only with `hidden` (and never
/// `.git`), files only with `files`, folders first, each sorted case-insensitively.
fn arrange(dir: &Path, entries: Vec<Entry>, files: bool, hidden: bool) -> Vec<Item> {
    let mut out: Vec<Item> = entries
        .into_iter()
        .filter(|entry| {
            let dot = entry.name.starts_with('.');
            (!dot || hidden && entry.name != ".git") && (entry.folder || files)
        })
        .map(|Entry { name, folder }| Item {
            path: dir.join(&name),
            hidden: name.starts_with('.'),
            name,
            folder,
        })
        .collect();
    out.sort_by_key(|item| (!item.folder, item.name.to_lowercase()));
    out
}

/// A row's text: dimmed for a name starting with a dot.
fn dimmed(text: String, hidden: bool) -> egui::RichText {
    let text = egui::RichText::new(text);
    if hidden { text.weak() } else { text }
}

/// Makes the rows of this `ui` [`ROW`] apart, whatever the padding of buttons is.
fn row_spacing(ui: &mut egui::Ui) {
    let text = ui.text_style_height(&egui::TextStyle::Body);
    let gap = ui.spacing().item_spacing.y;
    ui.spacing_mut().button_padding = egui::vec2(4.0, ((ROW - gap - text) / 2.0).max(0.0));
}

#[cfg(test)]
mod tests {
    #[test]
    fn rows_are_a_lists_whatever_buttons_are() {
        let ctx = egui::Context::default();
        // Buttons at the new default size: the tree's rows don't follow them.
        let mut ys = Vec::new();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
            super::row_spacing(ui);
            for _ in 0..3 {
                ys.push(ui.selectable_label(false, "row").rect.top());
            }
        });
        let pitch = ys[1] - ys[0];
        assert!((pitch - super::ROW).abs() <= 1.0, "{pitch}");
        assert!((ys[2] - ys[1] - pitch).abs() < 0.01);
    }

    #[test]
    fn a_right_click_gives_the_apps_menu_the_row_or_the_root_below() {
        let dir = std::env::temp_dir().join(format!("patina-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        let ctx = egui::Context::default();
        let mut tree = super::FolderTree::new(dir.clone(), "dir".into()).files(true);
        let frame = |tree: &mut super::FolderTree, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 400.0),
                )),
                ..Default::default()
            };
            let mut asked_now = Vec::new();
            let _ = ctx.run_ui(input, |ui| {
                tree.poll();
                tree.show_with_menu(ui, std::path::Path::new(""), &mut |_, path, folder| {
                    asked_now.push((path.to_path_buf(), folder));
                });
            });
            asked_now.pop()
        };
        let start = std::time::Instant::now();
        while !matches!(tree.children.get(&dir), Some(super::Children::Loaded(_))) {
            assert!(start.elapsed().as_secs() < 5, "never listed");
            frame(&mut tree, vec![]);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        frame(&mut tree, vec![]);
        let click = |y: f32| {
            let pos = egui::pos2(40.0, y);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: Default::default(),
            };
            vec![egui::Event::PointerMoved(pos), button(true), button(false)]
        };
        // The file, the tree's second row.
        frame(&mut tree, click(super::ROW * 1.5));
        assert_eq!(frame(&mut tree, vec![]), Some((dir.join("a.txt"), false)));
        // Well below the rows: the menu there is the root's.
        frame(&mut tree, click(390.0));
        assert_eq!(frame(&mut tree, vec![]), Some((dir.clone(), true)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn relist_shows_a_new_file_without_a_spinner_between() {
        let dir = std::env::temp_dir().join(format!("patina-relist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        let ctx = egui::Context::default();
        let mut tree = super::FolderTree::new(dir.clone(), "dir".into()).files(true);
        let names = |tree: &super::FolderTree| match tree.children.get(&dir) {
            Some(super::Children::Loaded(list)) => {
                Some(list.iter().map(|i| i.name.clone()).collect::<Vec<_>>())
            }
            _ => None,
        };
        let wait = |tree: &mut super::FolderTree, want: usize| {
            let start = std::time::Instant::now();
            while start.elapsed().as_secs() < 5 {
                tree.poll();
                if names(tree).is_some_and(|n| n.len() == want) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("never listed {want}");
        };
        tree.request(&dir, &ctx);
        wait(&mut tree, 1);
        assert_eq!(tree.listed().collect::<Vec<_>>(), vec![dir.as_path()]);
        std::fs::write(dir.join("b.txt"), "").unwrap();
        tree.relist(&dir, &ctx);
        // The old listing stays until the new one comes.
        assert!(names(&tree).is_some());
        wait(&mut tree, 2);
        assert_eq!(names(&tree).unwrap(), ["a.txt", "b.txt"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whether egui flagged a widget id clash (a red box and a fire) in any
    /// frame while the tree loaded and opened `target`.
    fn clash_while_opening(files: bool) -> Vec<String> {
        let dir =
            std::env::temp_dir().join(format!("patina-clash-test-{}-{files}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["a/b/c", "a/b/d", "a/e", "f/g"]
            .into_iter()
            .map(String::from)
            .chain((0..60).map(|n| format!("a/b/c/n{n}/m")))
        {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        std::fs::write(dir.join("a/b/c/x.txt"), b"").unwrap();
        let mut tree = FolderTree::new(dir.clone(), "root".into()).files(files);
        tree.reveal(&dir.join("a/b/c"));
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        let mut clashes = Vec::new();
        for frame in 0..40 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 600.0),
                )),
                time: Some(frame as f64 * 0.05),
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                tree.poll();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        tree.show(ui, &dir);
                    });
            });
            for s in &out.shapes {
                if let egui::epaint::Shape::Text(t) = &s.shape
                    && t.galley.text().contains('\u{1F525}')
                {
                    clashes.push(format!("frame {frame}: {}", t.galley.text()));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&dir);
        clashes
    }

    #[test]
    fn opening_folders_clashes_no_ids() {
        for files in [false, true] {
            assert_eq!(
                clash_while_opening(files),
                Vec::<String>::new(),
                "files={files}"
            );
        }
    }

    use super::*;

    #[test]
    fn lists_only_visible_subfolders_sorted() {
        let dir = std::env::temp_dir().join(format!("patina-tree-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["beta", "Alpha", ".hidden", "gamma/deeper"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        std::fs::write(dir.join("song.mp3"), b"").unwrap();
        let names = |files| -> Vec<String> {
            list(&dir, files, false)
                .unwrap()
                .into_iter()
                .map(|item| item.name)
                .collect()
        };
        assert_eq!(names(false), ["Alpha", "beta", "gamma"]);
        // Files come after the folders, hidden ones still skipped.
        std::fs::write(dir.join("Apple.rs"), b"").unwrap();
        std::fs::write(dir.join(".env"), b"").unwrap();
        assert_eq!(
            names(true),
            ["Alpha", "beta", "gamma", "Apple.rs", "song.mp3"]
        );
        // With hidden on, dotted names are listed and marked, `.git` still not.
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let shown: Vec<(String, bool)> = list(&dir, true, true)
            .unwrap()
            .into_iter()
            .map(|item| (item.name, item.hidden))
            .collect();
        assert_eq!(
            shown,
            [
                (".hidden".into(), true),
                ("Alpha".into(), false),
                ("beta".into(), false),
                ("gamma".into(), false),
                (".env".into(), true),
                ("Apple.rs".into(), false),
                ("song.mp3".into(), false),
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_lister_s_entries_are_arranged_the_same() {
        let entries = [
            Entry {
                name: "b.rs".into(),
                folder: false,
            },
            Entry {
                name: ".git".into(),
                folder: true,
            },
            Entry {
                name: "src".into(),
                folder: true,
            },
            Entry {
                name: "A.rs".into(),
                folder: false,
            },
        ];
        let names = |files| -> Vec<String> {
            let entries = entries
                .iter()
                .map(|e| Entry {
                    name: e.name.clone(),
                    folder: e.folder,
                })
                .collect();
            arrange(Path::new("/remote/p"), entries, files, false)
                .into_iter()
                .map(|item| item.path.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names(false), ["/remote/p/src"]);
        assert_eq!(
            names(true),
            ["/remote/p/src", "/remote/p/A.rs", "/remote/p/b.rs"]
        );
    }

    #[test]
    fn a_filter_lists_matches_flat_by_name() {
        let dir = std::env::temp_dir().join(format!("patina-tree-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/deep")).unwrap();
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        for f in [
            "src/deep/Needle.rs",
            "src/other.rs",
            "docs/a.md",
            "docs/needle.md",
        ] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let mut tree = FolderTree::new(dir.clone(), "p".into()).files(true);
        let ctx = egui::Context::default();
        // Listing is on threads: scan until nothing is pending.
        let mut found = (Vec::new(), true);
        for _ in 0..200 {
            tree.poll();
            found = tree.scan("needle", &ctx);
            if !found.1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!found.1, "scan finished");
        let names: Vec<String> = found
            .0
            .iter()
            .map(|i| {
                i.path
                    .strip_prefix(&dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        // Only the matches, by name, whatever folder they're in.
        assert_eq!(names, ["docs/needle.md", "src/deep/Needle.rs"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_filter_is_fuzzy() {
        // Case and separators don't matter.
        assert_eq!(fuzzy("HOW-IT-WORKS.md", "how it works"), Some(0));
        assert_eq!(fuzzy("HOW-IT-WORKS.md", "howitworks"), Some(0));
        assert_eq!(fuzzy("how_it_works.md", "How-It"), Some(0));
        // Words in any order, then letters in order.
        assert_eq!(fuzzy("HOW-IT-WORKS.md", "works how"), Some(1));
        assert_eq!(fuzzy("HOW-IT-WORKS.md", "hwrk"), Some(2));
        assert_eq!(fuzzy("HOW-IT-WORKS.md", "hw"), None);
        assert_eq!(fuzzy("README.md", "how it works"), None);
        assert_eq!(fuzzy("README.md", "  "), None);
    }

    /// One frame of the tree's filter box and list, with `events` pressed.
    fn frame(
        ctx: &egui::Context,
        tree: &mut FolderTree,
        events: Vec<egui::Event>,
    ) -> Option<PathBuf> {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut opened = None;
        let _ = ctx.run_ui(input, |ui| {
            tree.poll();
            tree.filter_box(ui);
            opened = tree.show(ui, Path::new(""));
        });
        opened
    }

    fn press(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn ctrl_n_and_p_move_through_matches_and_enter_opens() {
        let dir = std::env::temp_dir().join(format!("patina-tree-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["a.rs", "b.rs", "c.rs"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let mut tree = FolderTree::new(dir.clone(), "p".into()).files(true);
        tree.set_filter(".rs");
        let ctx = egui::Context::default();
        ctx.memory_mut(|m| m.request_focus(egui::Id::new("folder_tree_filter")));
        let none = egui::Modifiers::NONE;
        // Let the folder be listed.
        for _ in 0..100 {
            frame(&ctx, &mut tree, vec![]);
            if !tree.scan(".rs", &ctx).1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        frame(&ctx, &mut tree, vec![]);
        frame(
            &ctx,
            &mut tree,
            vec![press(egui::Key::N, egui::Modifiers::CTRL)],
        );
        frame(
            &ctx,
            &mut tree,
            vec![press(egui::Key::N, egui::Modifiers::CTRL)],
        );
        frame(
            &ctx,
            &mut tree,
            vec![press(egui::Key::P, egui::Modifiers::CTRL)],
        );
        assert_eq!(tree.cursor, 1);
        frame(&ctx, &mut tree, vec![press(egui::Key::ArrowDown, none)]);
        frame(&ctx, &mut tree, vec![press(egui::Key::ArrowDown, none)]);
        assert_eq!(tree.cursor, 2, "stops at the last match");
        frame(&ctx, &mut tree, vec![press(egui::Key::ArrowUp, none)]);
        let opened = frame(&ctx, &mut tree, vec![press(egui::Key::Enter, none)]);
        assert_eq!(opened, Some(dir.join("b.rs")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_keyboard_moves_through_rows_opens_folders_and_files() {
        let dir = std::env::temp_dir().join(format!("patina-tree-nav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("inner.rs"), b"").unwrap();
        std::fs::write(dir.join("top.rs"), b"").unwrap();
        let mut tree = FolderTree::new(dir.clone(), "p".into()).files(true);
        tree.set_keyboard(true);
        let ctx = egui::Context::default();
        let nothing = |tree: &mut FolderTree, nav: Option<Nav>| {
            tree.nav = nav;
            frame(&ctx, tree, vec![])
        };
        // Let the root be listed and drawn.
        for _ in 0..100 {
            nothing(&mut tree, None);
            if tree.rows.iter().any(|r| r.path == dir.join("top.rs")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let at = |tree: &FolderTree| tree.kb.clone();
        nothing(&mut tree, Some(Nav::Down));
        assert_eq!(
            at(&tree),
            Some(dir.join("sub")),
            "the first row is the root, then sub"
        );
        nothing(&mut tree, Some(Nav::Open));
        for _ in 0..100 {
            nothing(&mut tree, None);
            if tree
                .rows
                .iter()
                .any(|r| r.path == dir.join("sub").join("inner.rs"))
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        nothing(&mut tree, Some(Nav::Down));
        assert_eq!(
            at(&tree),
            Some(dir.join("sub").join("inner.rs")),
            "into the open folder"
        );
        nothing(&mut tree, Some(Nav::Close));
        assert_eq!(
            at(&tree),
            Some(dir.join("sub")),
            "h goes to the folder around a file"
        );
        nothing(&mut tree, Some(Nav::Close));
        nothing(&mut tree, None);
        let id = tree
            .rows
            .iter()
            .find(|r| r.path == dir.join("sub"))
            .and_then(|r| r.folder)
            .unwrap();
        // (Its body is drawn a moment longer, while it folds.)
        assert!(
            !CollapsingState::load_with_default_open(&ctx, id, true).is_open(),
            "and closes it"
        );
        nothing(&mut tree, Some(Nav::Bottom));
        assert_eq!(at(&tree), Some(dir.join("top.rs")));
        assert_eq!(
            nothing(&mut tree, Some(Nav::Activate)),
            Some(dir.join("top.rs")),
            "Enter opens a file"
        );
        nothing(&mut tree, Some(Nav::Top));
        assert_eq!(at(&tree), Some(dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_opened_in_one_tree_open_in_the_next() {
        let dir = std::env::temp_dir().join(format!("patina-tree-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a").join("b")).unwrap();
        std::fs::create_dir_all(dir.join("c")).unwrap();
        std::fs::write(dir.join("a").join("b").join("x.rs"), b"").unwrap();
        let ctx = egui::Context::default();
        let settle = |tree: &mut FolderTree, until: &Path| {
            for _ in 0..200 {
                frame(&ctx, tree, vec![]);
                if tree.rows.iter().any(|r| r.path == until) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        let mut tree = FolderTree::new(dir.clone(), "p".into()).files(true);
        tree.open_folders([dir.join("a"), dir.join("a").join("b")]);
        assert_eq!(
            tree.opened(&ctx),
            [dir.join("a"), dir.join("a").join("b")],
            "kept while they wait"
        );
        settle(&mut tree, &dir.join("a").join("b").join("x.rs"));
        // Some frames more, for the folders to finish opening.
        for _ in 0..5 {
            frame(&ctx, &mut tree, vec![]);
        }
        assert_eq!(
            tree.opened(&ctx),
            [dir.join("a"), dir.join("a").join("b")],
            "c stays shut"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_folder_is_an_error() {
        assert!(list(Path::new("/definitely/not/here"), true, false).is_err());
    }

    #[test]
    fn reveal_ignores_paths_outside_the_root() {
        let mut tree = FolderTree::new(PathBuf::from("/music"), "Music".into());
        tree.reveal(Path::new("/elsewhere/x"));
        assert!(tree.reveal.is_none());
        tree.reveal(Path::new("/music/a/b"));
        assert_eq!(tree.reveal.as_deref(), Some(Path::new("/music/a/b")));
    }
}
