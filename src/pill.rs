//! Pills: a large rounded input and buttons to go with it, for a screen built around a few big
//! controls (a login, a lock screen, a setup's steps), not for dialogs and panels, whose buttons
//! and inputs stay 24 px high (`dialog`, ADR-0034). From the Sector F Linux greeter and installer
//! (ADR-0043).
//!
//! - [`Field`]: text in a pill, [`SIZE`] by default: a ring while it has the keys, a blinking
//!   caret, dots for a secret. It isn't an egui `TextEdit`, whose undo history would keep copies
//!   of a password: the app hands it the keys ([`Field::type_into`]) and says whether it has the
//!   focus, and a secret is zeroed when cleared ([`wipe`]). Editing is at the end only.
//! - [`button`]: a pill button, as big as a field or the size given, in the accent, or the error
//!   colour for something that destroys ([`Look`]).
//! - [`send`]: the round button over a field's right end that sends it, an arrow, or a spinner
//!   while what was sent is checked.
//! - [`close`]: a round cross for the top right of a card or a dialog, which closes or cancels it,
//!   in no language.
//! - [`shake`]: how far a refused field is moved sideways, for the shake a wrong password gets.
//!
//! A password dialog is a field with its send button at the dialog's width, and [`close`] in its
//! top right corner: no Authenticate or Cancel button, and no words on a button to translate.

use std::time::Duration;

use egui::{
    Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

/// A field's and a button's size.
pub const SIZE: Vec2 = vec2(340.0, 46.0);
/// How long a refused field shakes, in seconds.
pub const SHAKE: f32 = 0.45;

/// How far to move a refused field sideways, `since` seconds after it was refused: a shake that
/// dies away over [`SHAKE`], then 0. Draw the field (and its [`send`] button) that far over, and
/// repaint every frame until it's done.
pub fn shake(since: f32) -> f32 {
    if !(0.0..SHAKE).contains(&since) {
        return 0.0;
    }
    (since * 45.0).sin() * 10.0 * (1.0 - since / SHAKE)
}

/// The longest secret a field takes, in bytes; its room is kept this size so it's never moved.
pub const MAX_SECRET: usize = 1024;
/// The longest plain text a field takes, in bytes.
pub const MAX_TEXT: usize = 128;

/// Text in a pill. The app keeps the focus: it passes the frame's events to [`Self::type_into`]
/// while the field has it, and says so to [`Self::show`].
pub struct Field {
    pub text: String,
    /// Dots in place of the text, and zeroed when cleared.
    pub secret: bool,
    /// Shown greyed while the field is empty.
    pub hint: String,
}

/// How a field's ring is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Normal,
    /// In the error colour: the text was refused.
    Wrong,
    /// Dimmed, with no caret, while what was sent is checked.
    Busy,
}

impl Field {
    pub fn new(hint: impl Into<String>, secret: bool) -> Self {
        let room = if secret { MAX_SECRET } else { MAX_TEXT };
        Self {
            text: String::with_capacity(room),
            secret,
            hint: hint.into(),
        }
    }

    fn limit(&self) -> usize {
        if self.secret { MAX_SECRET } else { MAX_TEXT }
    }

    /// Empties the field, zeroing a secret.
    pub fn clear(&mut self) {
        if self.secret {
            wipe(&mut self.text);
        } else {
            self.text.clear();
        }
    }

    /// Applies the keys typed this frame: text, Backspace, and Ctrl+Backspace, Ctrl+U or Escape
    /// to clear. Whether the text changed.
    pub fn type_into(&mut self, events: &[egui::Event]) -> bool {
        let mut changed = false;
        for event in events {
            match event {
                egui::Event::Text(text) => {
                    let text: String = text.chars().filter(|c| !c.is_control()).collect();
                    if !text.is_empty() && self.text.len() + text.len() <= self.limit() {
                        self.text.push_str(&text);
                        changed = true;
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => match key {
                    egui::Key::Backspace if modifiers.ctrl => {
                        changed |= !self.text.is_empty();
                        self.clear();
                    }
                    egui::Key::Backspace => {
                        changed |= self.text.pop().is_some();
                    }
                    egui::Key::Escape => {
                        changed |= !self.text.is_empty();
                        self.clear();
                    }
                    egui::Key::U if modifiers.ctrl => {
                        changed |= !self.text.is_empty();
                        self.clear();
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        changed
    }

    /// Draws the pill, `size` big ([`SIZE`] usually), and answers clicks on it. `trailing` is the
    /// width kept clear at the right end, for a [`send`] button drawn over it.
    pub fn show(
        &self,
        ui: &mut Ui,
        size: Vec2,
        focused: bool,
        tone: Tone,
        trailing: f32,
    ) -> Response {
        let visuals = ui.visuals().clone();
        let time = ui.input(|i| i.time);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        let radius = CornerRadius::same((size.y / 2.0) as u8);
        let painter = ui.painter().clone();
        painter.rect_filled(rect, radius, visuals.extreme_bg_color);
        let ring = match (tone, focused) {
            (Tone::Wrong, _) => Stroke::new(2.0, visuals.error_fg_color),
            (_, true) => Stroke::new(2.0, visuals.selection.bg_fill),
            (_, false) => Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
        };
        painter.rect_stroke(rect, radius, ring, StrokeKind::Inside);

        let busy = tone == Tone::Busy;
        let left = rect.left() + 22.0;
        let room = rect.right() - trailing - 14.0 - left;
        let centre = rect.center().y;
        let ink = visuals
            .text_color()
            .gamma_multiply(if busy { 0.45 } else { 1.0 });
        let font = FontId::proportional(16.0);
        let count = self.text.chars().count();
        let mut caret_x = left - 2.0;

        if self.secret {
            // Dots from the left, the newest last.
            let step = 15.0;
            let shown = count.min(((room / step) as usize).max(1));
            for i in 0..shown {
                painter.circle_filled(pos2(left + 4.0 + i as f32 * step, centre), 4.5, ink);
            }
            caret_x = left - 2.0 + shown as f32 * step;
        } else if count > 0 {
            // The text, its end in view when it's longer than the room.
            let galley = painter.layout_no_wrap(self.text.clone(), font.clone(), ink);
            let offset = (room - galley.size().x).min(0.0);
            let clipped = painter.with_clip_rect(egui::Rect::from_min_max(
                pos2(left - 4.0, rect.top()),
                pos2(left + room + 4.0, rect.bottom()),
            ));
            let width = galley.size().x;
            clipped.galley(
                pos2(left + offset, centre - galley.size().y / 2.0),
                galley,
                ink,
            );
            caret_x = left + offset + width + 1.0;
        }
        if count == 0 {
            painter.text(
                pos2(left + 2.0, centre),
                Align2::LEFT_CENTER,
                &self.hint,
                font,
                visuals.weak_text_color(),
            );
        }
        if focused && !busy {
            if (time * 2.0) as i64 % 2 == 0 {
                painter.line_segment(
                    [
                        pos2(caret_x, centre - size.y * 0.22),
                        pos2(caret_x, centre + size.y * 0.22),
                    ],
                    Stroke::new(1.5, visuals.text_color()),
                );
            }
            // The caret blinks on its own.
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        response
    }
}

/// Empties a secret, zeroing its bytes first, and keeps its room ([`MAX_SECRET`]) so the next one
/// typed is never moved, leaving a copy behind.
pub fn wipe(secret: &mut String) {
    let mut bytes = std::mem::take(secret).into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
    secret.reserve(MAX_SECRET);
}

/// The fill and ink of a pill button: `accent` when it can be pressed, lighter while hovered;
/// greyed when it can't.
fn colours(
    ui: &Ui,
    response: &Response,
    ready: bool,
    accent: Color32,
    ink: Color32,
) -> (Color32, Color32) {
    if !ready {
        let v = ui.visuals();
        return (v.widgets.inactive.weak_bg_fill, v.weak_text_color());
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if response.hovered() {
        accent.gamma_multiply(0.85)
    } else {
        accent
    };
    (fill, ink)
}

/// How a [`button`] is filled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// The skin's accent: the button Enter presses.
    Accent,
    /// The error colour, for a step that destroys (erasing a disk).
    Danger,
}

/// A pill button `size` big ([`SIZE`], a field's, usually), filled as `look` says. Greyed and
/// still clickable when not `ready`: check `ready` with the click. While the work runs, pass its
/// label ("Working…").
pub fn button(ui: &mut Ui, text: &str, size: Vec2, look: Look, ready: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let v = ui.visuals();
    let (accent, ink) = match look {
        Look::Accent => (v.selection.bg_fill, v.selection.stroke.color),
        Look::Danger => (v.error_fg_color, v.panel_fill),
    };
    let radius = CornerRadius::same((size.y / 2.0) as u8);
    let painter = ui.painter();
    let ink = if crate::skin::monochrome(ui.ctx()) {
        // White, ringed in the accent, thicker while hovered: a field-sized
        // block of black is a lot of ink on an e-ink page.
        let ring = if ready { accent } else { v.weak_text_color() };
        let width = if ready && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            3.0
        } else {
            1.5
        };
        painter.rect_filled(rect, radius, v.panel_fill);
        painter.rect_stroke(rect, radius, Stroke::new(width, ring), StrokeKind::Inside);
        ring
    } else {
        let (fill, ink) = colours(ui, &response, ready, accent, ink);
        painter.rect_filled(rect, radius, fill);
        ink
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(17.0),
        ink,
    );
    response
}

/// The round button that sends a field, drawn in `rect` (a square over the field's right end:
/// pass the field `trailing` of its height). An arrow, or with `busy` a spinner.
pub fn send(ui: &mut Ui, rect: egui::Rect, ready: bool, busy: bool) -> Response {
    let response = ui.interact(rect, ui.auto_id_with("patina-pill-send"), Sense::click());
    let v = ui.visuals();
    let (fill, ink) = colours(
        ui,
        &response,
        ready,
        v.selection.bg_fill,
        v.selection.stroke.color,
    );
    let painter = ui.painter();
    let c = rect.center();
    painter.circle_filled(c, rect.width() / 2.0, fill);
    if busy {
        let angle = ui.input(|i| i.time) as f32 * 6.0;
        for k in 0..3 {
            let a = angle - k as f32 * 0.5;
            painter.circle_filled(
                c + vec2(a.cos(), a.sin()) * 8.0,
                2.6 - k as f32 * 0.7,
                ink.gamma_multiply(1.0 - k as f32 * 0.3),
            );
        }
        ui.ctx().request_repaint();
    } else {
        let line = Stroke::new(2.0, ink);
        painter.line_segment([c - vec2(6.0, 0.0), c + vec2(6.0, 0.0)], line);
        painter.line_segment([c + vec2(6.0, 0.0), c + vec2(1.0, -5.0)], line);
        painter.line_segment([c + vec2(6.0, 0.0), c + vec2(1.0, 5.0)], line);
    }
    response
}

/// How big [`close`] is: at least 24 px, as anything clickable (ADR-0022).
pub const CLOSE: f32 = 28.0;

/// A round cross that closes or cancels what it's in, drawn in a [`CLOSE`]-sized square centred on
/// `centre` (for a card, [`CLOSE`] in from its top right corner). Filled while hovered.
pub fn close(ui: &mut Ui, centre: egui::Pos2) -> Response {
    let rect = egui::Rect::from_center_size(centre, Vec2::splat(CLOSE));
    let response = ui.interact(rect, ui.auto_id_with("patina-pill-close"), Sense::click());
    let v = ui.visuals();
    let ink = if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter()
            .circle_filled(centre, CLOSE / 2.0, v.widgets.hovered.weak_bg_fill);
        v.strong_text_color()
    } else {
        v.text_color()
    };
    let (d, stroke) = (5.0, Stroke::new(1.5, ink));
    let painter = ui.painter();
    painter.line_segment([centre + vec2(-d, -d), centre + vec2(d, d)], stroke);
    painter.line_segment([centre + vec2(-d, d), centre + vec2(d, -d)], stroke);
    response
}

/// The square [`send`] takes over the right end of a field drawn in `field`.
pub fn send_rect(field: egui::Rect) -> egui::Rect {
    let side = field.height() - 12.0;
    egui::Rect::from_center_size(
        pos2(field.right() - field.height() / 2.0, field.center().y),
        vec2(side, side),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> egui::Event {
        egui::Event::Text(text.into())
    }

    fn key(key: egui::Key, ctrl: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl,
                ..Default::default()
            },
        }
    }

    #[test]
    fn typing_appends_and_backspace_removes_from_the_end() {
        let mut f = Field::new("Name", false);
        assert!(f.type_into(&[typed("Al"), typed("ice")]));
        assert_eq!(f.text, "Alice");
        assert!(f.type_into(&[key(egui::Key::Backspace, false)]));
        assert_eq!(f.text, "Alic");
        assert!(!Field::new("x", false).type_into(&[key(egui::Key::Backspace, false)]));
    }

    #[test]
    fn escape_and_ctrl_u_clear_and_a_secret_keeps_its_room() {
        let mut f = Field::new("Password", true);
        f.type_into(&[typed("hunter2")]);
        assert!(f.type_into(&[key(egui::Key::Escape, false)]));
        assert!(f.text.is_empty());
        assert!(f.text.capacity() >= MAX_SECRET);
        f.type_into(&[typed("again"), key(egui::Key::U, true)]);
        assert!(f.text.is_empty());
        assert!(!f.type_into(&[key(egui::Key::Backspace, true)]));
    }

    #[test]
    fn a_shake_dies_away() {
        assert_eq!(shake(-1.0), 0.0);
        assert_eq!(shake(SHAKE), 0.0);
        assert!(shake(0.03).abs() > 5.0);
        assert!(shake(0.4).abs() < 2.0);
    }

    #[test]
    fn control_characters_are_dropped_and_the_length_is_capped() {
        let mut f = Field::new("Name", false);
        f.type_into(&[typed("a\tb\nc")]);
        assert_eq!(f.text, "abc");
        f.type_into(&[typed(&"x".repeat(500))]);
        assert!(f.text.len() <= MAX_TEXT);
    }
}
