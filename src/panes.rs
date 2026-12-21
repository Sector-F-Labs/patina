//! The pane area (ADR-0046): the body of a professional app, as an IDE's, Blender's or an image
//! editor's, tiled into panes the user splits, resizes and drags about. Each pane holds pane tabs
//! ([`crate::pane_tabs`]) of the app's own items, such as files and terminals; each item is in
//! one pane at a time. One pane is active: the one the keyboard and the menus mean.
//! Moved from Programmer (its ADR-0045), whose tree is Teleprinter's.
//!
//! [`Panes`] is the model, kept by the app (one per window tab): the tree of rows and columns,
//! each pane's tabs and the active pane, and [`LayoutEntry`] to keep it in a config. [`PaneArea`]
//! draws it in three steps, so the app draws each pane itself between them:
//!
//! ```no_run
//! # use patina::panes::{PaneArea, Panes};
//! # use patina::pane_tabs::{PaneTabAction, PaneTabs};
//! # fn f(ui: &mut egui::Ui, panes: &mut Panes<u32>) {
//! let area = PaneArea::begin(ui, "editor", panes);
//! for &(id, rect) in area.tiles() {
//!     let mut ui = area.pane_ui(ui, id, rect);
//!     let Some(pane) = panes.pane(id).cloned() else { continue };
//!     let titles: Vec<String> = pane.items.iter().map(|item| format!("Item {item}")).collect();
//!     let bar = PaneTabs::new(&titles, pane.shown).id_salt(("tabs", id)).show(&mut ui);
//!     for (i, tab) in bar.tabs.iter().enumerate() {
//!         if tab.drag_started() {
//!             area.drag_tab(&ui, pane.items[i]);
//!         }
//!     }
//!     if bar.bar.drag_started() {
//!         area.drag_pane(&ui, id);
//!     }
//!     if let Some(PaneTabAction::Show(i)) = bar.action {
//!         panes.show(pane.items[i]);
//!     }
//!     // ... what the pane shows ...
//! }
//! area.end(ui, panes);
//! # }
//! ```

mod tree;

use egui::{Id, Rect, Ui};
use serde::{Deserialize, Serialize};

pub use tree::{Dir, Divider, MIN_RATIO, Node, PaneId, Side};

/// A pane: its tabs, which it shows, and the app's own state for it (`S`), such as whether a
/// side column of it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Pane<T, S = ()> {
    pub id: PaneId,
    /// Its tabs, in their bar's order.
    pub items: Vec<T>,
    /// Which of `items` it shows.
    pub shown: usize,
    pub state: S,
}

impl<T: Copy, S> Pane<T, S> {
    pub fn shown(&self) -> Option<T> {
        self.items.get(self.shown).copied()
    }
}

/// The panes of a pane area, each with tabs of `T`, the app's items (an id each, `Copy`), and
/// state `S` the app keeps per pane. There is always at least one pane.
#[derive(Debug, Clone, PartialEq)]
pub struct Panes<T, S = ()> {
    pub tree: Node,
    panes: Vec<Pane<T, S>>,
    pub active: PaneId,
    next: PaneId,
}

impl<T, S: Default> Default for Panes<T, S> {
    fn default() -> Self {
        Panes {
            tree: Node::Leaf(0),
            panes: vec![Pane {
                id: 0,
                items: Vec::new(),
                shown: 0,
                state: S::default(),
            }],
            active: 0,
            next: 1,
        }
    }
}

impl<T: Copy + PartialEq, S: Default> Panes<T, S> {
    pub fn pane(&self, id: PaneId) -> Option<&Pane<T, S>> {
        self.panes.iter().find(|p| p.id == id)
    }

    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane<T, S>> {
        self.panes.iter_mut().find(|p| p.id == id)
    }

    /// The active pane's state.
    pub fn state(&self) -> Option<&S> {
        self.pane(self.active).map(|p| &p.state)
    }

    /// The panes in the layout's order: left to right, top to bottom.
    pub fn ids(&self) -> Vec<PaneId> {
        self.tree.panes()
    }

    pub fn several(&self) -> bool {
        self.panes.len() > 1
    }

    /// What the active pane shows.
    pub fn shown(&self) -> Option<T> {
        self.pane(self.active)?.shown()
    }

    /// What every pane shows.
    pub fn visible(&self) -> Vec<T> {
        self.panes.iter().filter_map(Pane::shown).collect()
    }

    /// The pane `item` is in.
    pub fn find(&self, item: T) -> Option<PaneId> {
        self.panes
            .iter()
            .find(|p| p.items.contains(&item))
            .map(|p| p.id)
    }

    pub fn contains(&self, item: T) -> bool {
        self.find(item).is_some()
    }

    pub fn activate(&mut self, id: PaneId) {
        if self.pane(id).is_some() {
            self.active = id;
        }
    }

    /// Shows `item` in its pane, and makes that pane the active one. One in no pane yet opens in
    /// the active pane, after what it shows.
    pub fn show(&mut self, item: T) {
        if let Some(id) = self.find(item) {
            self.active = id;
        } else {
            let active = self.active;
            let Some(pane) = self.pane_mut(active) else {
                return;
            };
            let at = if pane.items.is_empty() {
                0
            } else {
                pane.shown + 1
            };
            pane.items.insert(at, item);
        }
        let active = self.active;
        if let Some(pane) = self.pane_mut(active)
            && let Some(i) = pane.items.iter().position(|i| *i == item)
        {
            pane.shown = i;
        }
    }

    /// Opens `item` in a new pane on `side` of the active one, and makes it active.
    pub fn open_beside(&mut self, item: T, side: Side) {
        if let Some(id) = self.find(item) {
            self.take(item, id);
        }
        let new = self.new_pane(vec![item]);
        if !self.tree.split_side(self.active, side, new) {
            // The active pane was the one emptied and dropped: beside the first, then.
            let first = self.ids()[0];
            self.tree.split_side(first, side, new);
        }
        self.active = new;
    }

    fn new_pane(&mut self, items: Vec<T>) -> PaneId {
        let id = self.next;
        self.next += 1;
        self.panes.push(Pane {
            id,
            items,
            shown: 0,
            state: S::default(),
        });
        id
    }

    /// Takes `item` out of pane `id`, and the pane out of the layout if that empties it (but never
    /// the last pane).
    fn take(&mut self, item: T, id: PaneId) {
        let Some(pane) = self.pane_mut(id) else {
            return;
        };
        let Some(i) = pane.items.iter().position(|x| *x == item) else {
            return;
        };
        pane.items.remove(i);
        if pane.shown > i || pane.shown == pane.items.len() {
            pane.shown = pane.shown.saturating_sub(1);
        }
        if pane.items.is_empty() && self.panes.len() > 1 {
            self.drop_pane(id);
        }
    }

    /// Takes pane `id` out of the tree; the keyboard goes to its neighbour.
    fn drop_pane(&mut self, id: PaneId) {
        let next = self.neighbour(id);
        self.tree.remove(id);
        self.panes.retain(|p| p.id != id);
        if self.active == id {
            self.active = next;
        }
    }

    /// The pane before `id` in the layout, or after it if it's first: where the keyboard goes when
    /// it closes.
    fn neighbour(&self, id: PaneId) -> PaneId {
        let ids = self.ids();
        let i = ids.iter().position(|p| *p == id).unwrap_or(0);
        if i > 0 {
            ids[i - 1]
        } else {
            ids.get(1).copied().unwrap_or(id)
        }
    }

    /// Forgets `item`: its pane shows the tab next to it, and goes if it was its last.
    pub fn remove(&mut self, item: T) {
        if let Some(id) = self.find(item) {
            self.take(item, id);
        }
    }

    /// Moves `item` to pane `to`: into its tabs (`None`), or into a new pane on `side` of it, as a
    /// tiling window manager moves windows. An item alone in its pane moves the pane itself.
    pub fn move_item(&mut self, item: T, to: PaneId, side: Option<Side>) {
        let Some(from) = self.find(item) else { return };
        if self.pane(to).is_none() {
            return;
        }
        let alone = self.pane(from).is_some_and(|p| p.items.len() == 1);
        match side {
            None if from == to => {}
            None => {
                self.take(item, from);
                self.active = to;
                self.show(item);
            }
            Some(_) if from == to && alone => {}
            Some(side) if alone => {
                self.tree.move_pane(from, to, side);
                self.active = from;
            }
            Some(side) => {
                self.take(item, from);
                let new = self.new_pane(vec![item]);
                self.tree.split_side(to, side, new);
                self.active = new;
            }
        }
    }

    /// Moves pane `from` to `side` of pane `to`, or swaps the two (`None`).
    pub fn move_pane(&mut self, from: PaneId, to: PaneId, side: Option<Side>) {
        match side {
            None => self.tree.swap(from, to),
            Some(side) => {
                self.tree.move_pane(from, to, side);
            }
        }
        self.active = from;
    }

    /// Splits the active pane, moving what it shows into a new pane to its right or below. False
    /// when that's its only tab, so there's nothing to split off: the app opens something new
    /// there instead, as Programmer starts a terminal.
    pub fn split(&mut self, dir: Dir) -> bool {
        let Some(pane) = self.pane(self.active) else {
            return false;
        };
        let (Some(item), true) = (pane.shown(), pane.items.len() > 1) else {
            return false;
        };
        let side = if dir == Dir::Right {
            Side::Right
        } else {
            Side::Bottom
        };
        self.move_item(item, self.active, Some(side));
        true
    }

    /// The layout to keep, each item written as `name` gives it (`E`, such as an index into the
    /// app's open files); items `name` has no word for are left out.
    pub fn entry<E: Copy + PartialEq>(&self, name: impl Fn(T) -> Option<E>) -> LayoutEntry<E, S>
    where
        S: Clone,
    {
        let ids = self.ids();
        let index = |id: PaneId| ids.iter().position(|p| *p == id).unwrap_or(0);
        LayoutEntry {
            tree: NodeEntry::from_node(&self.tree, &index),
            panes: ids
                .iter()
                .filter_map(|id| self.pane(*id))
                .map(|p| {
                    let items: Vec<E> = p.items.iter().filter_map(|i| name(*i)).collect();
                    let shown = p
                        .shown()
                        .and_then(&name)
                        .and_then(|s| items.iter().position(|i| *i == s));
                    PaneEntry {
                        items,
                        shown: shown.unwrap_or(0),
                        state: p.state.clone(),
                    }
                })
                .collect(),
            active: index(self.active),
        }
    }

    /// The layout as it was kept, each item found by `find`. A pane left with nothing goes,
    /// unless it's the last. A kept layout that doesn't hold together gives the default.
    pub fn restore<E: Copy>(entry: &LayoutEntry<E, S>, find: impl Fn(E) -> Option<T>) -> Self
    where
        S: Clone,
    {
        let mut panes = Panes {
            tree: entry.tree.to_node(),
            panes: Vec::new(),
            active: 0,
            next: entry.panes.len() as PaneId,
        };
        let mut leaves = panes.tree.panes();
        leaves.sort_unstable();
        // Each pane once, and every pane in the tree.
        if leaves != (0..entry.panes.len() as PaneId).collect::<Vec<_>>() {
            return Panes::default();
        }
        for (i, kept) in entry.panes.iter().enumerate() {
            let items: Vec<T> = kept.items.iter().filter_map(|i| find(*i)).collect();
            let shown = kept
                .items
                .get(kept.shown)
                .and_then(|s| find(*s))
                .and_then(|s| items.iter().position(|i| *i == s));
            panes.panes.push(Pane {
                id: i as PaneId,
                items,
                shown: shown.unwrap_or(0),
                state: kept.state.clone(),
            });
        }
        panes.active = (entry.active as PaneId).min(panes.next.saturating_sub(1));
        let empty: Vec<PaneId> = panes
            .panes
            .iter()
            .filter(|p| p.items.is_empty())
            .map(|p| p.id)
            .collect();
        for id in empty {
            if panes.panes.len() > 1 {
                panes.drop_pane(id);
            }
        }
        panes
    }
}

/// A pane area as kept in a config: the tree, with each leaf an index into `panes`, each pane's
/// items written as `E`, and its state `S` written in with them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    default,
    bound(deserialize = "E: Deserialize<'de>, S: Deserialize<'de> + Default")
)]
pub struct LayoutEntry<E, S = ()> {
    pub tree: NodeEntry,
    pub panes: Vec<PaneEntry<E, S>>,
    pub active: usize,
}

impl<E, S> Default for LayoutEntry<E, S> {
    fn default() -> Self {
        LayoutEntry {
            tree: NodeEntry::default(),
            panes: Vec::new(),
            active: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeEntry {
    Pane(usize),
    Row(Vec<(NodeEntry, f32)>),
    Column(Vec<(NodeEntry, f32)>),
}

impl Default for NodeEntry {
    fn default() -> Self {
        NodeEntry::Pane(0)
    }
}

impl NodeEntry {
    fn from_node(node: &Node, index: &dyn Fn(PaneId) -> usize) -> Self {
        match node {
            Node::Leaf(id) => NodeEntry::Pane(index(*id)),
            Node::Split { dir, children } => {
                let children = children
                    .iter()
                    .map(|(c, w)| (NodeEntry::from_node(c, index), *w))
                    .collect();
                match dir {
                    Dir::Right => NodeEntry::Row(children),
                    Dir::Down => NodeEntry::Column(children),
                }
            }
        }
    }

    fn to_node(&self) -> Node {
        let split = |dir, children: &[(NodeEntry, f32)]| match children {
            [] => Node::Leaf(0),
            [(only, _)] => only.to_node(),
            _ => Node::Split {
                dir,
                children: children
                    .iter()
                    .map(|(c, w)| (c.to_node(), w.max(0.01)))
                    .collect(),
            },
        };
        match self {
            NodeEntry::Pane(i) => Node::Leaf(*i as PaneId),
            NodeEntry::Row(children) => split(Dir::Right, children),
            NodeEntry::Column(children) => split(Dir::Down, children),
        }
    }
}

/// A pane as kept: its items, which it showed, and its state, whose fields sit beside these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    default,
    bound(deserialize = "E: Deserialize<'de>, S: Deserialize<'de> + Default")
)]
pub struct PaneEntry<E, S = ()> {
    pub items: Vec<E>,
    pub shown: usize,
    #[serde(flatten)]
    pub state: S,
}

impl<E, S: Default> Default for PaneEntry<E, S> {
    fn default() -> Self {
        PaneEntry {
            items: Vec::new(),
            shown: 0,
            state: S::default(),
        }
    }
}

/// What's being dragged across the pane area, kept between frames.
#[derive(Clone, Copy)]
enum Dragging<T> {
    Tab(T),
    Pane(PaneId),
}

/// What happened in the pane area this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaneAreaResponse {
    /// A press in this pane made it the active one.
    pub activated: Option<PaneId>,
    /// A tab or a pane was dropped somewhere new: give the keyboard to what's shown.
    pub moved: bool,
}

/// One frame of a pane area, laid out over the `Ui`'s whole rectangle. [`PaneArea::begin`] lays
/// the panes out; the app draws each in [`PaneArea::pane_ui`], with its pane tabs, and calls
/// [`PaneArea::drag_tab`] or [`PaneArea::drag_pane`] when one starts to be dragged;
/// [`PaneArea::end`] draws the gaps and the active pane's border, resizes from the gaps, and
/// moves what's dragged by the rule of thirds: dropped on a pane's edge third it goes to that
/// side, on the middle a tab joins the pane's tabs and a pane swaps places.
pub struct PaneArea {
    id: Id,
    tiles: Vec<(PaneId, Rect)>,
    dividers: Vec<Divider>,
    gap: f32,
    activated: Option<PaneId>,
}

impl PaneArea {
    /// Lays `panes` out over `ui`'s rectangle, one pixel apart when there are several, and makes
    /// a pane pressed in the active one, before anything in it is drawn.
    pub fn begin<T: Copy + PartialEq, S: Default>(
        ui: &mut Ui,
        id_salt: impl egui::AsId,
        panes: &mut Panes<T, S>,
    ) -> Self {
        let id = Id::new(id_salt);
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        let gap = if panes.several() {
            stroke.width.max(1.0)
        } else {
            0.0
        };
        let (tiles, dividers) = panes.tree.layout(ui.max_rect(), gap);
        let pressed = ui.input(|i| {
            if i.pointer.any_pressed() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        let mut activated = None;
        if let Some(pos) = pressed
            && let Some((pane, _)) = tiles.iter().find(|(_, r)| r.contains(pos))
            && *pane != panes.active
        {
            panes.activate(*pane);
            activated = Some(*pane);
        }
        PaneArea {
            id,
            tiles,
            dividers,
            gap,
            activated,
        }
    }

    /// Each pane and its rectangle, in the layout's order.
    pub fn tiles(&self) -> &[(PaneId, Rect)] {
        &self.tiles
    }

    /// The pane under `pos`, as for a file dropped on the window.
    pub fn pane_at(&self, pos: egui::Pos2) -> Option<PaneId> {
        self.tiles
            .iter()
            .find(|(_, r)| r.contains(pos))
            .map(|(id, _)| *id)
    }

    /// A `Ui` for pane `pane`, filling `rect` top to bottom and clipped to it.
    pub fn pane_ui(&self, ui: &mut Ui, pane: PaneId, rect: Rect) -> Ui {
        let builder = egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min))
            .id_salt((self.id, "pane", pane));
        let mut child = ui.new_child(builder);
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child
    }

    /// A pane tab for `item` started to be dragged: [`PaneArea::end`] moves it where it's dropped.
    pub fn drag_tab<T: Copy + Send + Sync + 'static>(&self, ui: &Ui, item: T) {
        ui.data_mut(|d| d.insert_temp(self.id.with("dragging"), Dragging::Tab(item)));
    }

    /// Pane `pane` started to be dragged, by its bar's empty part.
    pub fn drag_pane(&self, ui: &Ui, pane: PaneId) {
        ui.data_mut(|d| d.insert_temp(self.id.with("dragging"), Dragging::<()>::Pane(pane)));
    }

    /// Draws the gaps and the active pane's border, resizes from the gaps, and moves what's being
    /// dragged.
    pub fn end<T, S>(self, ui: &mut Ui, panes: &mut Panes<T, S>) -> PaneAreaResponse
    where
        T: Copy + PartialEq + Send + Sync + 'static,
        S: Default,
    {
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        for divider in &self.dividers {
            ui.painter().rect_filled(divider.rect, 0.0, stroke.color);
        }
        if panes.several()
            && let Some((_, rect)) = self.tiles.iter().find(|(id, _)| *id == panes.active)
        {
            let accent = egui::Stroke::new(1.5, ui.visuals().selection.bg_fill);
            ui.painter()
                .rect_stroke(*rect, 0.0, accent, egui::StrokeKind::Inside);
        }
        for (i, divider) in self.dividers.iter().enumerate() {
            self.divider(ui.ctx(), i, divider, panes);
        }
        let moved = self.drag_to_move(ui.ctx(), panes);
        PaneAreaResponse {
            activated: self.activated,
            moved,
        }
    }

    /// The handle in the gap between two neighbouring panes, for resizing them: at least `GRAB`
    /// wide, over the panes' edges where the gap is narrower.
    fn divider<T: Copy + PartialEq, S: Default>(
        &self,
        ctx: &egui::Context,
        i: usize,
        divider: &Divider,
        panes: &mut Panes<T, S>,
    ) {
        const GRAB: f32 = 8.0;
        let id = self.id.with(("divider", &divider.path, divider.index, i));
        let (c, size) = (divider.rect.center(), divider.rect.size());
        let handle = match divider.dir {
            Dir::Right => Rect::from_center_size(c, egui::vec2(size.x.abs().max(GRAB), size.y)),
            Dir::Down => Rect::from_center_size(c, egui::vec2(size.x, size.y.abs().max(GRAB))),
        };
        let gap = self.gap;
        egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(handle.min)
            .constrain(false)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(handle.size(), egui::Sense::drag());
                let cursor = match divider.dir {
                    Dir::Right => egui::CursorIcon::ResizeHorizontal,
                    Dir::Down => egui::CursorIcon::ResizeVertical,
                };
                let response = response.on_hover_cursor(cursor);
                if response.hovered() || response.dragged() {
                    let stroke = ui.visuals().widgets.hovered.fg_stroke;
                    let c = rect.center();
                    match divider.dir {
                        Dir::Right => ui.painter().vline(c.x, c.y - 20.0..=c.y + 20.0, stroke),
                        Dir::Down => ui.painter().hline(c.x - 20.0..=c.x + 20.0, c.y, stroke),
                    };
                }
                if response.dragged()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let area = divider.area;
                    let ratio = match divider.dir {
                        Dir::Right => (pos.x - area.left()) / (area.width() - gap),
                        Dir::Down => (pos.y - area.top()) / (area.height() - gap),
                    };
                    panes.tree.set_ratio(&divider.path, divider.index, ratio);
                }
            });
    }

    /// While a tab or a pane is dragged: show where it would go, and put it there on release.
    fn drag_to_move<T, S>(&self, ctx: &egui::Context, panes: &mut Panes<T, S>) -> bool
    where
        T: Copy + PartialEq + Send + Sync + 'static,
        S: Default,
    {
        let key = self.id.with("dragging");
        let tab = ctx.data(|d| d.get_temp::<Dragging<T>>(key));
        let pane = ctx.data(|d| d.get_temp::<Dragging<()>>(key));
        let dragging = match (tab, pane) {
            (Some(Dragging::Tab(item)), _) => Dragging::Tab(item),
            (_, Some(Dragging::Pane(id))) => Dragging::Pane(id),
            _ => return false,
        };
        let (pos, released) = ctx.input(|i| (i.pointer.interact_pos(), !i.pointer.primary_down()));
        let from = match dragging {
            Dragging::Tab(item) => panes.find(item),
            Dragging::Pane(id) => Some(id),
        };
        let alone = from
            .and_then(|f| panes.pane(f))
            .is_some_and(|p| p.items.len() == 1);
        // Nowhere to go: the only tab of the only pane, or a pane with no others.
        let Some(from) =
            from.filter(|_| panes.several() || (matches!(dragging, Dragging::Tab(_)) && !alone))
        else {
            if released || from.is_none() {
                ctx.data_mut(|d| d.remove::<Dragging<T>>(key));
                ctx.data_mut(|d| d.remove::<Dragging<()>>(key));
            }
            return false;
        };
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        // A pane, or a tab alone in its pane, can't be dropped on itself; a tab with others can,
        // to split off on that side.
        let onto_self = matches!(dragging, Dragging::Tab(_)) && !alone;
        let target = pos.and_then(|p| {
            self.tiles
                .iter()
                .find(|(id, rect)| (*id != from || onto_self) && rect.contains(p))
        });
        let drop = target
            .zip(pos)
            .map(|((id, rect), p)| (*id, *rect, Side::zone(*rect, p)));
        let drop = drop.filter(|(id, _, side)| !(*id == from && side.is_none()));

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            self.id.with("drop-preview"),
        ));
        let style = ctx.global_style();
        let accent = style.visuals.selection.bg_fill;
        if let Some((_, rect)) = self.tiles.iter().find(|(id, _)| *id == from) {
            painter.rect_stroke(
                *rect,
                4.0,
                egui::Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
        }
        if let Some((_, rect, side)) = drop {
            let (area, label) = match (side, dragging) {
                (None, Dragging::Pane(_)) => (rect, crate::fl!("pane-swap")),
                (None, Dragging::Tab(_)) => (rect, crate::fl!("pane-move-here")),
                (Some(side), _) => (side.half(rect), crate::fl!("pane-move-here")),
            };
            painter.rect_filled(area, 4.0, accent.gamma_multiply(0.35));
            painter.rect_stroke(
                area,
                4.0,
                egui::Stroke::new(2.0, accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::TextStyle::Heading.resolve(&style),
                style.visuals.strong_text_color(),
            );
        }
        if !released {
            return false;
        }
        ctx.data_mut(|d| d.remove::<Dragging<T>>(key));
        ctx.data_mut(|d| d.remove::<Dragging<()>>(key));
        let Some((to, _, side)) = drop else {
            return false;
        };
        match dragging {
            Dragging::Tab(item) => panes.move_item(item, to, side),
            Dragging::Pane(id) => panes.move_pane(id, to, side),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Item {
        File(u64),
        Terminal(u64),
    }
    use Item::{File, Terminal};

    fn items<S: Default>(panes: &Panes<Item, S>) -> Vec<Vec<Item>> {
        panes
            .ids()
            .iter()
            .map(|id| panes.pane(*id).unwrap().items.clone())
            .collect()
    }

    #[test]
    fn items_open_in_the_active_pane_after_what_it_shows() {
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        panes.show(File(2));
        panes.show(File(1));
        panes.show(File(3));
        assert_eq!(items(&panes), [vec![File(1), File(3), File(2)]]);
        assert_eq!(panes.shown(), Some(File(3)));
    }

    #[test]
    fn opening_beside_makes_a_pane_that_takes_the_keyboard() {
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        panes.open_beside(Terminal(7), Side::Right);
        assert_eq!(items(&panes), [vec![File(1)], vec![Terminal(7)]]);
        assert_eq!(panes.shown(), Some(Terminal(7)));
        // Showing the file again moves the keyboard back to its pane.
        panes.show(File(1));
        assert_eq!(panes.active, panes.ids()[0]);
    }

    #[test]
    fn closing_a_panes_last_tab_closes_the_pane_but_never_the_last() {
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        panes.open_beside(Terminal(7), Side::Right);
        panes.remove(Terminal(7));
        assert_eq!(items(&panes), [vec![File(1)]]);
        assert_eq!(
            panes.shown(),
            Some(File(1)),
            "the keyboard goes to the neighbour"
        );
        panes.remove(File(1));
        assert_eq!(items(&panes), [Vec::<Item>::new()]);
        assert_eq!(panes.shown(), None);
    }

    #[test]
    fn splitting_moves_the_shown_tab_out_unless_it_is_alone() {
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        assert!(!panes.split(Dir::Right), "one tab: nothing to split off");
        panes.show(File(2));
        assert!(panes.split(Dir::Down));
        assert_eq!(items(&panes), [vec![File(1)], vec![File(2)]]);
        assert!(matches!(panes.tree, Node::Split { dir: Dir::Down, .. }));
        assert_eq!(panes.shown(), Some(File(2)));
    }

    #[test]
    fn dropping_a_tab_in_a_panes_middle_joins_its_tabs_and_on_an_edge_makes_a_pane() {
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        panes.show(File(2));
        panes.open_beside(Terminal(7), Side::Right);
        let (left, right) = (panes.ids()[0], panes.ids()[1]);
        panes.move_item(File(2), right, None);
        assert_eq!(items(&panes), [vec![File(1)], vec![Terminal(7), File(2)]]);
        assert_eq!(panes.shown(), Some(File(2)));
        panes.move_item(Terminal(7), left, Some(Side::Bottom));
        assert_eq!(
            items(&panes),
            [vec![File(1)], vec![Terminal(7)], vec![File(2)]]
        );
        // Alone in its pane, a tab moves the pane: it leaves its place.
        let bottom = panes.find(Terminal(7)).unwrap();
        panes.move_item(Terminal(7), right, Some(Side::Top));
        assert_eq!(
            panes.find(Terminal(7)),
            Some(bottom),
            "the same pane, moved"
        );
        assert_eq!(
            items(&panes),
            [vec![File(1)], vec![Terminal(7)], vec![File(2)]]
        );
        let Node::Split {
            dir: Dir::Right,
            children,
        } = &panes.tree
        else {
            panic!("{:?}", panes.tree)
        };
        assert!(
            matches!(children[1].0, Node::Split { dir: Dir::Down, .. }),
            "7 over 2 on the right"
        );
        // Its last tab dragged into another pane, a pane goes.
        panes.move_item(Terminal(7), left, None);
        assert_eq!(items(&panes), [vec![File(1), Terminal(7)], vec![File(2)]]);
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Extra {
        symbols: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Kept {
        File(usize),
        Terminal(usize),
    }

    #[test]
    fn the_layout_and_each_panes_state_come_back_as_they_were_kept() {
        let mut panes = Panes::<Item, Extra>::default();
        panes.show(File(10));
        panes.show(File(11));
        panes.open_beside(Terminal(20), Side::Right);
        panes.move_item(
            File(11),
            panes.find(Terminal(20)).unwrap(),
            Some(Side::Bottom),
        );
        panes.show(File(10));
        let active = panes.active;
        panes.pane_mut(active).unwrap().state.symbols = true;
        let name = |i| match i {
            File(id) => Some(Kept::File(id as usize - 10)),
            Terminal(id) => Some(Kept::Terminal(id as usize - 20)),
        };
        let text = toml::to_string(&panes.entry(name)).unwrap();
        assert!(
            text.contains("symbols = true"),
            "the state sits beside the items:\n{text}"
        );
        let entry: LayoutEntry<Kept, Extra> = toml::from_str(&text).unwrap();
        let back = Panes::restore(&entry, |e| match e {
            Kept::File(i) => Some(File(i as u64 + 10)),
            Kept::Terminal(i) => Some(Terminal(i as u64 + 20)),
        });
        assert_eq!(items(&back), items(&panes));
        assert_eq!(back.shown(), Some(File(10)));
        assert!(back.state().unwrap().symbols, "its state too");
        // A terminal that didn't come back leaves no empty pane.
        let back = Panes::restore(&entry, |e| match e {
            Kept::File(i) => Some(File(i as u64 + 10)),
            Kept::Terminal(_) => None,
        });
        assert_eq!(items(&back), [vec![File(10)], vec![File(11)]]);
    }

    thread_local! {
        static TIME: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    }

    /// A frame of an 800 by 600 pane area: each pane's tabs a 100 px wide strip along its top,
    /// dragged as pane tabs are; the response and the panes' rectangles.
    fn frame(
        ctx: &egui::Context,
        panes: &mut Panes<Item>,
        events: Vec<egui::Event>,
    ) -> (PaneAreaResponse, Vec<(PaneId, Rect)>) {
        let time = TIME.with(|t| {
            t.set(t.get() + 0.05);
            t.get()
        });
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            time: Some(time),
            ..Default::default()
        };
        let mut out = (PaneAreaResponse::default(), Vec::new());
        let _ = ctx.run_ui(input, |ui| {
            let area = PaneArea::begin(ui, "test", panes);
            for &(id, rect) in area.tiles() {
                let mut ui = area.pane_ui(ui, id, rect);
                let items = panes.pane(id).unwrap().items.clone();
                ui.horizontal(|ui| {
                    for (i, item) in items.iter().enumerate() {
                        let tab = ui.add_sized(
                            [100.0, 30.0],
                            egui::Button::new(format!("{i}")).sense(egui::Sense::click_and_drag()),
                        );
                        if tab.drag_started() {
                            area.drag_tab(ui, *item);
                        }
                    }
                });
            }
            out.1 = area.tiles().to_vec();
            out.0 = area.end(ui, panes);
        });
        out
    }

    fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn a_tab_dropped_on_a_panes_right_third_splits_it() {
        let ctx = egui::Context::default();
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        panes.show(File(2));
        let (_, tiles) = frame(&ctx, &mut panes, vec![]);
        assert_eq!(tiles.len(), 1);
        let tab = egui::pos2(150.0, 15.0);
        frame(&ctx, &mut panes, vec![egui::Event::PointerMoved(tab)]);
        frame(&ctx, &mut panes, vec![pointer(tab, true)]);
        let right = egui::pos2(750.0, 300.0);
        for x in [300.0, 500.0, 750.0] {
            frame(
                &ctx,
                &mut panes,
                vec![egui::Event::PointerMoved(egui::pos2(x, 300.0))],
            );
        }
        let (response, _) = frame(&ctx, &mut panes, vec![pointer(right, false)]);
        assert!(response.moved);
        assert_eq!(items(&panes), [vec![File(1)], vec![File(2)]]);
        let (_, tiles) = frame(&ctx, &mut panes, vec![]);
        assert!(
            tiles[0].1.right() < tiles[1].1.left(),
            "side by side, a gap between"
        );
    }

    #[test]
    fn a_press_in_a_pane_makes_it_active() {
        let ctx = egui::Context::default();
        let mut panes = Panes::<Item>::default();
        panes.show(File(1));
        panes.open_beside(Terminal(7), Side::Right);
        let left = panes.ids()[0];
        let at = egui::pos2(200.0, 300.0);
        frame(&ctx, &mut panes, vec![egui::Event::PointerMoved(at)]);
        let (response, _) = frame(&ctx, &mut panes, vec![pointer(at, true)]);
        assert_eq!(response.activated, Some(left));
        assert_eq!(panes.shown(), Some(File(1)));
    }
}
