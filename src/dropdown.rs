//! A drop-down: a button showing what's chosen, with a down arrow, that opens a list to choose from
//! (ADR-0044). It's in place of egui's `ComboBox`, which lays its text out from the top of the room
//! it's given rather than the middle, so with a skin's button padding it sits off the line of the
//! buttons and labels beside it, and whose list is a combo's, not a menu's.
//!
//! A drop-down is a button's height, so it lines up in a row of buttons and labels with no
//! adjusting, and its list is drawn in Patina's menu style (`menu::style`), at least as wide as
//! the button.
//!
//! ```no_run
//! # fn f(ui: &mut patina::egui::Ui, channel: &mut usize) {
//! let names = ["Channel 1", "Channel 2"];
//! patina::dropdown::choose(ui, "channel", channel, &names);
//! # }
//! ```
//!
//! For a list that isn't a plain choice of names (a "System Default" first, a separator), build it
//! with [`Dropdown::show`].

use egui::{Align2, Id, InnerResponse, Popup, PopupCloseBehavior, Response, Sense, Ui, Vec2, vec2};

/// A drop-down: [`Dropdown::new`], then [`Dropdown::show`] with the list.
pub struct Dropdown {
    id: Id,
    text: String,
    width: Option<f32>,
}

impl Dropdown {
    /// A drop-down known by `id_salt` (unique among its siblings), showing `text`, what's chosen.
    pub fn new(id_salt: impl egui::AsId, text: impl Into<String>) -> Self {
        Self {
            id: Id::new(id_salt),
            text: text.into(),
            width: None,
        }
    }

    /// The button's width. By default it's as wide as its text; with a width, text too long for it
    /// is cut short with an ellipsis (a device's long name).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Draws the button and, while it's open, the list `add` draws: `selectable_label`s, usually.
    /// A click on one closes the list. The response is the button's; the inner value is `add`'s,
    /// while the list is open.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<Option<R>> {
        let id = ui.id().with(self.id);
        let popup = id.with("list");
        let open = Popup::is_id_open(ui.ctx(), popup);
        let response = button(ui, id, &self.text, self.width, open);
        let inner = Popup::menu(&response)
            .id(popup)
            .style(crate::menu::style)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                // At least as wide as the button, and wider for a longer name, never wrapping one.
                ui.set_min_width(response.rect.width() - ui.spacing().menu_margin.sum().x);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                add(ui)
            })
            .map(|r| r.inner);
        InnerResponse::new(inner, response)
    }
}

/// A drop-down choosing one of `names`, `chosen` being the index of the one chosen; its response
/// is `changed` when another was chosen. As wide as the longest name.
pub fn choose(
    ui: &mut Ui,
    id_salt: impl egui::AsId,
    chosen: &mut usize,
    names: &[&str],
) -> Response {
    let text = names.get(*chosen).copied().unwrap_or_default();
    // As wide as the widest name, so the button doesn't change size with the choice.
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widest = names
        .iter()
        .map(|n| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(n.to_string(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0, f32::max);
    let width = widest + extra(ui);
    let mut picked = None;
    let mut response = Dropdown::new(id_salt, text).width(width).show(ui, |ui| {
        for (i, name) in names.iter().enumerate() {
            if ui.selectable_label(*chosen == i, *name).clicked() {
                picked = Some(i);
            }
        }
    });
    if let Some(i) = picked.filter(|i| i != chosen) {
        *chosen = i;
        response.response.mark_changed();
    }
    response.response
}

/// The width a drop-down adds to its text: the padding either side and the arrow.
fn extra(ui: &Ui) -> f32 {
    let s = ui.spacing();
    2.0 * s.button_padding.x + s.icon_spacing + s.icon_width
}

/// The button: a button's height and look, the text at the left, an arrow at the right.
fn button(ui: &mut Ui, id: Id, text: &str, width: Option<f32>, open: bool) -> Response {
    let s = ui.spacing().clone();
    let font = egui::TextStyle::Button.resolve(ui.style());
    // Measured as a button measures its text, so the two are the same height to the pixel.
    let text_size = ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE)
            .size()
    });
    let height = (text_size.y + 2.0 * s.button_padding.y).max(s.interact_size.y);
    let natural = text_size.x + extra(ui);
    let size = vec2(width.unwrap_or(natural), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = if open {
        ui.visuals().widgets.open
    } else {
        *ui.style().interact(&response)
    };
    let painter = ui.painter();
    painter.rect(
        rect.expand(visuals.expansion),
        visuals.corner_radius,
        visuals.weak_bg_fill,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );
    // The arrow: a small triangle pointing down, at the right.
    let arrow = Align2::RIGHT_CENTER.align_size_within_rect(
        Vec2::splat(s.icon_width),
        rect.shrink2(vec2(s.button_padding.x, 0.0)),
    );
    let a = egui::Rect::from_center_size(
        arrow.center(),
        vec2(arrow.width() * 0.7, arrow.height() * 0.45),
    );
    painter.add(egui::Shape::convex_polygon(
        vec![a.left_top(), a.right_top(), a.center_bottom()],
        visuals.fg_stroke.color,
        egui::Stroke::NONE,
    ));
    // The text, cut short with an ellipsis if it doesn't fit before the arrow.
    let room = (arrow.left() - s.icon_spacing - rect.left() - s.button_padding.x).max(0.0);
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_string(), font, visuals.text_color());
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let at = egui::pos2(
        rect.left() + s.button_padding.x,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(at, galley, visuals.text_color());
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lays out one frame of a row holding a button and a drop-down; their rects.
    fn row(ctx: &egui::Context) -> (egui::Rect, egui::Rect) {
        let mut rects = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.horizontal(|ui| {
                let button = ui.button("Refresh").rect;
                let mut chosen = 0;
                let drop = choose(ui, "d", &mut chosen, &["One", "A much longer name"]);
                rects = Some((button, drop.rect));
            });
        });
        rects.unwrap()
    }

    #[test]
    fn a_drop_down_lines_up_with_a_button_in_a_row() {
        let ctx = egui::Context::default();
        crate::skin::Skin::default_skin().apply(&ctx);
        let (button, drop) = row(&ctx);
        assert_eq!(button.height(), drop.height());
        assert_eq!(button.top(), drop.top());
    }

    #[test]
    fn a_choice_is_as_wide_as_its_longest_name() {
        let ctx = egui::Context::default();
        let (_, drop) = row(&ctx);
        let (_, again) = row(&ctx);
        assert_eq!(drop.width(), again.width());
        assert!(drop.width() > 100.0);
    }
}
