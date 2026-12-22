//! Menus as every Patina app draws them (ADR-0023): egui's own menu style,
//! its flat buttons lit under the pointer, 18 px an item with 3 px between,
//! as Teleprinter's File, Edit and View menus are.
//!
//! A context menu opened with [`context`] and a menu drawn some other way,
//! as on the Patina desktop, with [`style`], look like the menus a menu bar
//! opens. The style is Patina's to change in one place.
//!
//! A [`Menus`] describes an app's menus as data (ADR-0036): items with shortcuts,
//! checks and radios, separators and submenus to any depth. `Menus::show`
//! draws them: as egui menus in the title bar, and on macOS in the screen's
//! menu bar, returning the action of the item clicked either way.
//!
//! ```no_run
//! # use patina::menu::{Entry, Menus};
//! # #[derive(Clone)] enum Action { Open, Grid }
//! # fn f(ui: &mut egui::Ui, grid: bool) {
//! let menus = Menus::new().menu("File", [
//!     Entry::item("Open…", Action::Open).shortcut(egui::KeyboardShortcut::new(
//!         egui::Modifiers::COMMAND, egui::Key::O)),
//!     Entry::separator(),
//!     Entry::item("Show Grid", Action::Grid).check(grid),
//! ]);
//! if let Some(action) = menus.show(ui) { /* handle it */ }
//! # }
//! ```

mod model;
#[cfg(target_os = "macos")]
mod native;
mod show;

pub use model::{Entry, Mark, Menu, Menus, Role};
pub use show::{is_native, set_native};

use egui::{InnerResponse, Popup, Response, Style, Ui};

/// A menu's style: egui's, as its menu bars use, with items that stay put
/// under the pointer. egui's takes the borders off but leaves the padding
/// that [`steady_visuals`](crate::skin::steady_visuals) gave idle controls
/// for them, so in a skin with borders a hovered item shrank and its text
/// moved.
pub fn style(style: &mut Style) {
    egui::containers::menu::menu_style(style);
    crate::skin::steady_visuals(&mut style.visuals);
}

/// The context menu `response` opens on a secondary click, as
/// `Response::context_menu` does but in Patina's [`style`].
pub fn context(response: &Response, add: impl FnOnce(&mut Ui)) -> Option<InnerResponse<()>> {
    Popup::context_menu(response).style(style).show(add)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_item_is_as_high_as_in_a_menu_bar() {
        let ctx = egui::Context::default();
        let mut height = 0.0;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.scope(|ui| {
                style(ui.style_mut());
                height = ui.button("Open").rect.height();
            });
        });
        assert_eq!(height, egui::Style::default().spacing.interact_size.y);
    }

    type Items = Vec<egui::Rect>;

    /// Two choices, a button and a submenu of two more choices, as apps draw them.
    fn items(ui: &mut Ui, main: &mut Items, sub: &mut Items) {
        main.push(ui.selectable_label(false, "One").rect);
        main.push(ui.selectable_label(true, "Two").rect);
        main.push(ui.button("Three").rect);
        let more = ui.menu_button("More", |ui| {
            sub.push(ui.selectable_label(false, "Four").rect);
            sub.push(ui.selectable_label(false, "Five").rect);
        });
        main.push(more.response.rect);
    }

    /// Where the items' text is painted.
    fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Pos2)> {
        let names = ["One", "Two", "Three", "More", "Four", "Five"];
        let mut found: Vec<_> = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos)),
                _ => None,
            })
            .filter(|(t, _)| names.contains(&t.as_str()))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    /// Opens the menu `draw` draws on the control whose rect it returns, and checks that
    /// pointing at each item, and at a submenu's, moves no item and no text.
    fn holds_still(
        what: &str,
        skin: &str,
        button: egui::PointerButton,
        draw: impl Fn(&mut Ui, &mut Items, &mut Items) -> egui::Rect,
    ) {
        let ctx = egui::Context::default();
        crate::skin::Skin::parse(skin).unwrap().apply(&ctx);
        let time = std::cell::Cell::new(0.0);
        let frame = |events: Vec<egui::Event>| {
            time.set(time.get() + 0.5);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                time: Some(time.get()),
                events,
                ..Default::default()
            };
            let (mut main, mut sub, mut opener) = Default::default();
            let out = ctx.run_ui(input, |ui| {
                (main, sub) = Default::default();
                opener = Some(draw(ui, &mut main, &mut sub));
            });
            (main, sub, texts(&out.shapes), opener.unwrap())
        };
        let point = |at: egui::Pos2| {
            frame(vec![egui::Event::PointerMoved(at)]);
            frame(vec![]);
            frame(vec![])
        };
        let at = frame(vec![]).3.center();
        point(at);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Default::default(),
            }]);
        }
        let away = egui::pos2(790.0, 590.0);
        let (rest, _, text, _) = point(away);
        assert_eq!(rest.len(), 4, "{what} is open");
        for (i, r) in rest[..3].iter().enumerate() {
            let (main, _, moved, _) = point(r.center());
            assert_eq!(main, rest, "{what}: item {i}");
            assert_eq!(moved, text, "{what}: text, item {i}");
        }
        let (_, rest, text, _) = point(rest[3].center());
        assert_eq!(rest.len(), 2, "{what}: the submenu is open");
        for (i, r) in rest.iter().enumerate() {
            let (_, sub, moved, _) = point(r.center());
            assert_eq!(sub, rest, "{what}: submenu item {i}");
            assert_eq!(moved, text, "{what}: text, submenu item {i}");
        }
    }

    #[test]
    fn pointing_at_a_menus_items_moves_nothing_in_any_skin() {
        use egui::PointerButton::{Primary, Secondary};
        for (file, skin) in crate::skin::BUILT_IN {
            holds_still(&format!("{file}, drop-down"), skin, Primary, |ui, m, s| {
                crate::dropdown::Dropdown::new("d", "Choose")
                    .show(ui, |ui| items(ui, m, s))
                    .response
                    .rect
            });
            holds_still(&format!("{file}, context"), skin, Secondary, |ui, m, s| {
                let on = ui.button("Right-click me");
                context(&on, |ui| items(ui, m, s));
                on.rect
            });
            holds_still(&format!("{file}, title bar"), skin, Primary, |ui, m, s| {
                let style = crate::frame::FrameStyle::from_visuals(ui.visuals());
                let mut rect = egui::Rect::NOTHING;
                crate::frame::TitleBar::new("", &style).menu_bar(true).show(
                    ui,
                    |ui| rect = ui.menu_button("File", |ui| items(ui, m, s)).response.rect,
                    |_| {},
                );
                rect
            });
        }
    }
}
