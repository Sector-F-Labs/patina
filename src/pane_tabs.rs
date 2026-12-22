//! Pane tabs: the bar at the top of a pane of the window, whose tabs switch what that pane shows
//! (ADR-0045). Window tabs ([`crate::tabs`]) are in the title bar and switch the whole window;
//! pane tabs are inside it, one bar to a pane, as an editor's open files and terminals.
//! Moved from Programmer (its ADR-0045).
//!
//! The app owns its tabs, as with window tabs: [`PaneTabs::show`] takes their titles and the
//! shown index and returns a [`PaneTabAction`], which the app applies. It also hands back each
//! tab's response and the bar's empty part, for the app's own hover text, menu items, and
//! dragging tabs or the pane.
//!
//! ```no_run
//! # use patina::pane_tabs::{PaneTabAction, PaneTabs};
//! # fn f(ui: &mut egui::Ui, titles: &[String], shown: &mut usize) {
//! let bar = PaneTabs::new(titles, *shown).id_salt("editor").show(ui);
//! match bar.action {
//!     Some(PaneTabAction::Show(i)) => *shown = i,
//!     Some(action) => { /* close action.closes(titles.len()) */ }
//!     None => {}
//! }
//! # }
//! ```

use egui::{Id, Rect, Response, Ui, pos2, vec2};

/// A pane tab's height, and so the bar's.
pub const HEIGHT: f32 = 32.0;

/// The width of a tab's close button.
const CROSS: f32 = 20.0;

/// What the user did to a pane's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PaneTabAction {
    /// Show this tab: a click.
    Show(usize),
    /// Close this tab: its cross, a middle click or its menu.
    Close(usize),
    /// Close every tab but this one, from its menu.
    CloseOthers(usize),
    /// Close the tabs after this one, from its menu.
    CloseRight(usize),
    /// Close the tabs before this one, from its menu.
    CloseLeft(usize),
}

impl PaneTabAction {
    /// The tabs this closes, of `count`, in order; none for `Show`.
    pub fn closes(self, count: usize) -> Vec<usize> {
        match self {
            Self::Show(_) => Vec::new(),
            Self::Close(i) => (i < count).then_some(i).into_iter().collect(),
            Self::CloseOthers(i) => (0..count).filter(|&j| j != i).collect(),
            Self::CloseRight(i) => (i + 1..count).collect(),
            Self::CloseLeft(i) => (0..i.min(count)).collect(),
        }
    }
}

/// What a pane's bar gave back.
pub struct PaneTabsResponse {
    pub action: Option<PaneTabAction>,
    /// Each tab's response, by index: add hover text, start a drag, find where it is.
    pub tabs: Vec<Response>,
    /// The bar's empty part, under the tabs: it senses clicks and drags, as a pane's title bar
    /// would, for the app to move the pane or open a menu of its own.
    pub bar: Response,
}

/// Adds items to tab `usize`'s menu (see [`PaneTabs::tab_menu`]).
pub type TabMenu<'a> = dyn FnMut(&mut Ui, usize) + 'a;

/// A pane's bar of tabs, the width of the pane and [`HEIGHT`] tall, scrolling sideways when the
/// tabs don't fit. Each tab is as wide as its title. The shown one is filled in the selection
/// colour, with the selection's text; the others light up when hovered. A closable tab has a
/// cross at its end, and a middle click closes it too. Its right-click menu has the app's items,
/// then Close, Close Others, Close to the Right and Close to the Left.
pub struct PaneTabs<'a, T: AsRef<str>> {
    titles: &'a [T],
    shown: usize,
    id: Id,
    closable: bool,
    close_hints: &'a [&'a str],
    noun: Option<&'a str>,
    menu: Option<&'a mut TabMenu<'a>>,
}

impl<'a, T: AsRef<str>> PaneTabs<'a, T> {
    pub fn new(titles: &'a [T], shown: usize) -> Self {
        Self {
            titles,
            shown,
            id: Id::new("patina_pane_tabs"),
            closable: true,
            close_hints: &[],
            noun: None,
            menu: None,
        }
    }

    /// One for each pane: its bar's id, and its tabs' and scroll's under it.
    pub fn id_salt(mut self, salt: impl egui::AsId) -> Self {
        self.id = Id::new(salt);
        self
    }

    /// Whether tabs can be closed; on by default. Off: no cross, no middle-click close, and no
    /// close items in the menu.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Each tab's cross's hover text, by index, as "Close File (Ctrl+Shift+W)" or "Stop and
    /// Close". Past the end, "Close Tab", with [`PaneTabs::noun`]. Pass them translated.
    pub fn close_hints(mut self, hints: &'a [&'a str]) -> Self {
        self.close_hints = hints;
        self
    }

    /// What a tab is, for the cross's default hover text: "Tab" by default. Pass it translated.
    pub fn noun(mut self, noun: &'a str) -> Self {
        self.noun = Some(noun);
        self
    }

    /// More items for each tab's right-click menu, before the close items: called with the menu
    /// and the tab's index, as an editor's Split Right. Close the menu with `ui.close()` after
    /// acting.
    pub fn tab_menu(mut self, menu: &'a mut TabMenu<'a>) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Tab `i`'s id.
    pub fn tab_id(&self, i: usize) -> Id {
        self.id.with(("tab", i))
    }

    pub fn show(mut self, ui: &mut Ui) -> PaneTabsResponse {
        let mut menu = self.menu.take();
        let noun = self
            .noun
            .map_or_else(|| crate::fl!("tab-noun"), str::to_string);
        let default_hint = crate::fl!("tab-close", noun = noun.as_str());
        // The bar's empty part, made before the tabs, which are over it and so take their own
        // clicks and drags.
        let rest = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), HEIGHT));
        let bar = ui.interact(rest, self.id.with("bar"), egui::Sense::click_and_drag());
        let mut action = None;
        let mut tabs = Vec::with_capacity(self.titles.len());
        let count = self.titles.len();
        egui::Frame::side_top_panel(ui.style())
            .inner_margin(egui::Margin::symmetric(8, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::horizontal()
                    .id_salt(self.id.with("scroll"))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (i, title) in self.titles.iter().enumerate() {
                                let hint =
                                    self.close_hints.get(i).copied().unwrap_or(&default_hint);
                                let (response, shown, close) = tab(
                                    ui,
                                    self.tab_id(i),
                                    title.as_ref(),
                                    i == self.shown,
                                    self.closable.then_some(hint),
                                );
                                if close {
                                    action = Some(PaneTabAction::Close(i));
                                } else if shown {
                                    action = Some(PaneTabAction::Show(i));
                                }
                                if self.closable || menu.is_some() {
                                    crate::menu::context(&response, |ui| {
                                        if let Some(menu) = menu.as_mut() {
                                            menu(ui, i);
                                            if self.closable {
                                                ui.separator();
                                            }
                                        }
                                        if self.closable {
                                            let items = [
                                                (
                                                    crate::fl!("pane-tab-close"),
                                                    true,
                                                    PaneTabAction::Close(i),
                                                ),
                                                (
                                                    crate::fl!("pane-tab-close-others"),
                                                    count > 1,
                                                    PaneTabAction::CloseOthers(i),
                                                ),
                                                (
                                                    crate::fl!("pane-tab-close-right"),
                                                    i + 1 < count,
                                                    PaneTabAction::CloseRight(i),
                                                ),
                                                (
                                                    crate::fl!("pane-tab-close-left"),
                                                    i > 0,
                                                    PaneTabAction::CloseLeft(i),
                                                ),
                                            ];
                                            for (label, enabled, then) in items {
                                                if ui
                                                    .add_enabled(enabled, egui::Button::new(label))
                                                    .clicked()
                                                {
                                                    action = Some(then);
                                                    ui.close();
                                                }
                                            }
                                        }
                                    });
                                }
                                tabs.push(response);
                            }
                        });
                    });
            });
        ui.painter().hline(
            rest.x_range(),
            rest.bottom(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        PaneTabsResponse { action, tabs, bar }
    }
}

/// A pane tab titled `title`, filled when `shown`, with a cross whose hover text is `close` if
/// it has one: its response, whether it was clicked to show, and whether to close.
fn tab(
    ui: &mut Ui,
    id: Id,
    title: &str,
    shown: bool,
    close: Option<&str>,
) -> (Response, bool, bool) {
    let visuals = ui.visuals().clone();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let color = if shown {
        visuals.selection.stroke.color
    } else {
        visuals.text_color()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_string(), font.clone(), color);
    let x_width = if close.is_some() { CROSS } else { 0.0 };
    let end = if close.is_some() {
        6.0 + x_width + 4.0
    } else {
        10.0
    };
    let size = vec2(10.0 + galley.size().x + end, HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    let x_rect = Rect::from_min_size(
        pos2(rect.right() - x_width - 4.0, rect.top()),
        vec2(x_width, rect.height()),
    );
    let x_response = close.map(|_| ui.interact(x_rect, id.with("close"), egui::Sense::click()));
    let x_hovered = x_response.as_ref().is_some_and(Response::hovered);
    if shown {
        ui.painter()
            .rect_filled(rect, 0.0, visuals.selection.bg_fill);
    } else if response.hovered() || x_hovered {
        ui.painter()
            .rect_filled(rect, 0.0, visuals.widgets.hovered.weak_bg_fill);
    }
    ui.painter().galley(
        pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    let mut closed = response.middle_clicked() && close.is_some();
    let mut x_clicked = false;
    if let (Some(x_response), Some(hint)) = (x_response, close) {
        if x_hovered {
            ui.painter().rect_filled(
                x_rect.shrink2(vec2(2.0, 8.0)),
                3.0,
                visuals.widgets.hovered.bg_fill,
            );
        }
        let x_color = if x_hovered {
            visuals.strong_text_color()
        } else {
            visuals.weak_text_color()
        };
        ui.painter().text(
            x_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            font,
            x_color,
        );
        x_clicked = x_response.on_hover_text(hint).clicked();
        closed |= x_clicked;
    }
    let show = response.clicked() && !x_clicked;
    (response, show, closed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};
    use std::cell::Cell;

    const TITLES: [&str; 3] = ["one.rs", "two.rs", "Terminal"];

    thread_local! {
        static TIME: Cell<f64> = const { Cell::new(0.0) };
    }

    /// A frame of a pane's bar with three tabs, the second shown: its action and each tab's
    /// rectangle.
    fn bar(ctx: &egui::Context, events: Vec<Event>) -> (Option<PaneTabAction>, Vec<Rect>) {
        let time = TIME.with(|t| {
            t.set(t.get() + 0.05);
            t.get()
        });
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            events,
            time: Some(time),
            ..Default::default()
        };
        let mut out = (None, Vec::new());
        let _ = ctx.run_ui(input, |ui| {
            let bar = PaneTabs::new(&TITLES, 1).show(ui);
            out = (bar.action, bar.tabs.iter().map(|r| r.rect).collect());
        });
        out
    }

    fn button(pos: egui::Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn click(ctx: &egui::Context, at: egui::Pos2, with: PointerButton) -> Option<PaneTabAction> {
        bar(ctx, vec![Event::PointerMoved(at)]);
        bar(ctx, vec![button(at, with, true)]);
        bar(ctx, vec![button(at, with, false)]).0
    }

    #[test]
    fn a_click_shows_a_tab_and_its_cross_or_a_middle_click_closes_it() {
        let ctx = egui::Context::default();
        let (_, rects) = bar(&ctx, vec![]);
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[0].height(), HEIGHT);
        let title = pos2(rects[0].left() + 14.0, rects[0].center().y);
        assert_eq!(
            click(&ctx, title, PointerButton::Primary),
            Some(PaneTabAction::Show(0))
        );
        let cross = pos2(rects[2].right() - 4.0 - CROSS / 2.0, rects[2].center().y);
        assert_eq!(
            click(&ctx, cross, PointerButton::Primary),
            Some(PaneTabAction::Close(2))
        );
        assert_eq!(
            click(&ctx, title, PointerButton::Middle),
            Some(PaneTabAction::Close(0))
        );
    }

    #[test]
    fn a_menus_close_items_say_which_tabs_go() {
        let count = 4;
        assert_eq!(PaneTabAction::Show(1).closes(count), Vec::<usize>::new());
        assert_eq!(PaneTabAction::Close(1).closes(count), [1]);
        assert_eq!(PaneTabAction::CloseOthers(1).closes(count), [0, 2, 3]);
        assert_eq!(PaneTabAction::CloseRight(1).closes(count), [2, 3]);
        assert_eq!(PaneTabAction::CloseLeft(1).closes(count), [0]);
    }
}
