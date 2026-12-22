//! A compact colour picker with a hex field (ADR-0047): a saturation and value square, the colour
//! beside a hue bar, and one row of fields showing the colour as hex, RGB, HSV or CMYK, whichever is chosen under
//! it. It's in place of egui's picker, which has no hex.
//!
//! [`picker`] draws it where it is, in a sidebar or a dialog; [`button`] is a swatch that opens it
//! in a popup.
//!
//! ```no_run
//! # fn f(ui: &mut patina::egui::Ui, ink: &mut patina::egui::Color32) {
//! if patina::color::button(ui, ink).changed() {
//!     // redraw with the new ink
//! }
//! # }
//! ```
//!
//! It edits the red, green and blue; the colour's alpha is kept as it was.

use egui::ecolor::{HexColor, hsv_from_rgb, rgb_from_hsv};
use egui::{
    Color32, DragValue, Id, Mesh, Popup, PopupCloseBehavior, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

/// The picker's width.
pub const WIDTH: f32 = 224.0;
/// The height of the saturation and value square.
const SQUARE: f32 = 150.0;
/// The space between its parts.
const GAP: f32 = 4.0;
/// Where the hue bar starts, right of the swatch.
const HUE_LEFT: f32 = crate::dialog::BUTTON_HEIGHT + GAP;

/// How the fields show the colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Format {
    #[default]
    Hex,
    Rgb,
    Hsv,
    Cmyk,
}

impl Format {
    const ALL: [(Self, &str); 4] = [
        (Self::Hex, "Hex"),
        (Self::Rgb, "RGB"),
        (Self::Hsv, "HSV"),
        (Self::Cmyk, "CMYK"),
    ];
}

/// What a picker remembers between frames. Red, green and blue don't say everything that was set:
/// grey has no hue, black no saturation, and many CMYK values are the same colour. So the HSV and
/// CMYK last set are kept for as long as the colour is still the one they made.
#[derive(Clone)]
struct State {
    rgb: [u8; 3],
    /// Hue, saturation and value, each 0 to 1.
    hsv: [f32; 3],
    /// Cyan, magenta, yellow and black, each 0 to 1.
    cmyk: [f32; 4],
    /// The hex field's text while it has the keys.
    typing: Option<String>,
}

impl State {
    fn new(rgb: [u8; 3]) -> Self {
        let mut state = Self {
            rgb,
            hsv: [0.0; 3],
            cmyk: [0.0; 4],
            typing: None,
        };
        state.hsv = hsv_of(rgb, state.hsv);
        state.cmyk = cmyk_of(rgb);
        state
    }

    fn set_rgb(&mut self, rgb: [u8; 3]) {
        if rgb != self.rgb {
            self.rgb = rgb;
            self.hsv = hsv_of(rgb, self.hsv);
            self.cmyk = cmyk_of(rgb);
        }
    }

    fn set_hsv(&mut self, hsv: [f32; 3]) {
        let [h, s, v] = hsv;
        let rgb = bytes(rgb_from_hsv((h, s, v)));
        if rgb != self.rgb {
            self.rgb = rgb;
            self.cmyk = cmyk_of(rgb);
        }
        self.hsv = hsv;
    }

    fn set_cmyk(&mut self, cmyk: [f32; 4]) {
        let [c, m, y, k] = cmyk;
        self.set_rgb(bytes([c, m, y].map(|ink| (1.0 - ink) * (1.0 - k))));
        self.cmyk = cmyk;
    }
}

fn bytes(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// The HSV of `rgb`, keeping `before`'s hue for a grey and its saturation too for black.
fn hsv_of(rgb: [u8; 3], before: [f32; 3]) -> [f32; 3] {
    let (h, s, v) = hsv_from_rgb(rgb.map(|c| f32::from(c) / 255.0));
    let h = if s == 0.0 { before[0] } else { h };
    let s = if v == 0.0 { before[1] } else { s };
    [h, s, v]
}

fn cmyk_of(rgb: [u8; 3]) -> [f32; 4] {
    let rgb = rgb.map(|c| f32::from(c) / 255.0);
    let light = rgb[0].max(rgb[1]).max(rgb[2]);
    if light == 0.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let [c, m, y] = rgb.map(|c| (light - c) / light);
    [c, m, y, 1.0 - light]
}

fn hex_of([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Six hex digits, or three if `short`, with or without the `#`.
fn parse_hex(text: &str, short: bool) -> Option<[u8; 3]> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    let long_enough = digits.len() == 6 || (short && digits.len() == 3);
    if !long_enough || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [r, g, b, _] = HexColor::from_str_without_hash(digits)
        .ok()?
        .color()
        .to_array();
    Some([r, g, b])
}

/// A swatch of the colour that opens the [`picker`] in a popup, which stays open until a click
/// outside it or Escape. The response is the swatch's, `changed` when the colour is.
pub fn button(ui: &mut Ui, color: &mut Color32) -> Response {
    let height = ui
        .spacing()
        .interact_size
        .y
        .max(crate::dialog::BUTTON_HEIGHT);
    let (rect, mut response) = ui.allocate_exact_size(vec2(height * 2.0, height), Sense::click());
    let label = crate::fl!("color-pick");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ColorButton, true, &label));
    let mut changed = false;
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| changed = picker(ui, color).changed());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        swatch(
            ui,
            rect.expand(visuals.expansion),
            *color,
            visuals.bg_stroke,
        );
    }
    if changed {
        response.mark_changed();
    }
    response.on_hover_text(hex_of(rgb_of(*color)))
}

/// The picker itself, [`WIDTH`] wide. The response is `changed` when the colour is.
pub fn picker(ui: &mut Ui, color: &mut Color32) -> Response {
    let id = ui.auto_id_with("patina_color");
    let format_id = Id::new("patina_color_format");
    let rgb = rgb_of(*color);
    let mut state = ui
        .data(|d| d.get_temp::<State>(id))
        .unwrap_or_else(|| State::new(rgb));
    state.set_rgb(rgb);
    let mut format: Format = ui.data(|d| d.get_temp(format_id)).unwrap_or_default();

    let mut response = ui
        .vertical(|ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            // A button's height, in any style, and narrow enough for four fields.
            ui.spacing_mut().interact_size.y = crate::dialog::BUTTON_HEIGHT;
            ui.spacing_mut().button_padding = vec2(6.0, 4.0);
            square(ui, &mut state);
            ui.horizontal(|ui| {
                let size = Vec2::splat(crate::dialog::BUTTON_HEIGHT);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                hue_bar(ui, &mut state);
                // After the bar, so it shows this frame's hue.
                let [r, g, b] = state.rgb;
                swatch(ui, rect, Color32::from_rgb(r, g, b), Stroke::NONE);
            });
            ui.horizontal(|ui| fields(ui, id, format, &mut state));
            ui.horizontal(|ui| {
                let width = (WIDTH - 3.0 * GAP) / 4.0;
                for (each, name) in Format::ALL {
                    let chosen = egui::Button::selectable(format == each, name);
                    if ui
                        .add_sized(vec2(width, crate::dialog::BUTTON_HEIGHT), chosen)
                        .clicked()
                    {
                        format = each;
                        state.typing = None;
                    }
                }
            });
        })
        .response;

    let [r, g, b] = state.rgb;
    if state.rgb != rgb {
        *color = Color32::from_rgba_unmultiplied(r, g, b, color.a());
        state.rgb = rgb_of(*color);
        response.mark_changed();
    }
    ui.data_mut(|d| {
        d.insert_temp(id, state);
        d.insert_temp(format_id, format);
    });
    response
}

fn rgb_of(color: Color32) -> [u8; 3] {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    [r, g, b]
}

fn swatch(ui: &Ui, rect: Rect, color: Color32, outline: Stroke) {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    // The outline is what tells a swatch from the page when they're alike.
    let outline = if outline.is_empty() {
        ui.visuals().window_stroke
    } else {
        outline
    };
    let [r, g, b] = rgb_of(color);
    ui.painter().rect(
        rect,
        radius,
        Color32::from_rgb(r, g, b),
        outline,
        StrokeKind::Inside,
    );
}

/// Black or white, whichever shows on `rgb`.
fn contrast([r, g, b]: [u8; 3]) -> Color32 {
    let light = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if light > 140.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// A grid of `columns` by `rows` cells over `rect`, coloured at its corners by `at`, which takes
/// how far across and down, 0 to 1.
fn gradient(rect: Rect, columns: u32, rows: u32, at: impl Fn(f32, f32) -> [u8; 3]) -> Shape {
    let mut mesh = Mesh::default();
    for y in 0..=rows {
        for x in 0..=columns {
            let (across, down) = (x as f32 / columns as f32, y as f32 / rows as f32);
            let [r, g, b] = at(across, down);
            let point = rect.min + rect.size() * vec2(across, down);
            mesh.colored_vertex(point, Color32::from_rgb(r, g, b));
            if x < columns && y < rows {
                let i = y * (columns + 1) + x;
                mesh.add_triangle(i, i + 1, i + columns + 1);
                mesh.add_triangle(i + 1, i + columns + 2, i + columns + 1);
            }
        }
    }
    Shape::mesh(mesh)
}

/// Where the pointer is in `rect`, 0 to 1 each way, while it presses or drags there.
fn pointed(response: &Response, rect: Rect) -> Option<Vec2> {
    let at = response.interact_pointer_pos()?;
    let part = (at - rect.min) / rect.size();
    Some(vec2(part.x.clamp(0.0, 1.0), part.y.clamp(0.0, 1.0)))
}

/// Saturation across and value up, in the chosen hue.
fn square(ui: &mut Ui, state: &mut State) {
    let (rect, response) = ui.allocate_exact_size(vec2(WIDTH, SQUARE), Sense::click_and_drag());
    let label = crate::fl!("color-square");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, &label));
    if let Some(at) = pointed(&response, rect) {
        state.set_hsv([state.hsv[0], at.x, 1.0 - at.y]);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    let [h, s, v] = state.hsv;
    let painter = ui.painter();
    painter.add(gradient(rect, 16, 16, |x, y| {
        bytes(rgb_from_hsv((h, x, 1.0 - y)))
    }));
    let at = rect.min + rect.size() * vec2(s, 1.0 - v);
    painter
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .circle_stroke(at, 6.0, Stroke::new(2.0, contrast(state.rgb)));
}

/// The hues, red round to red.
fn hue_bar(ui: &mut Ui, state: &mut State) {
    let size = vec2(WIDTH - HUE_LEFT, crate::dialog::BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let label = crate::fl!("color-hue");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, true, &label));
    if let Some(at) = pointed(&response, rect) {
        state.set_hsv([at.x, state.hsv[1], state.hsv[2]]);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hue = |h: f32| bytes(rgb_from_hsv((h, 1.0, 1.0)));
    let bar = rect.shrink2(vec2(0.0, 4.0));
    let painter = ui.painter();
    // Six cells: the colour changes evenly between one primary or secondary and the next.
    painter.add(gradient(bar, 6, 1, |x, _| hue(x)));
    let h = state.hsv[0];
    let x = (rect.left() + rect.width() * h).clamp(rect.left() + 3.0, rect.right() - 3.0);
    let mark = Rect::from_center_size(pos2(x, rect.center().y), vec2(6.0, bar.height() + 4.0));
    painter.rect_stroke(
        mark,
        2.0,
        Stroke::new(2.0, contrast(hue(h))),
        StrokeKind::Inside,
    );
}

/// The row of fields for `format`.
fn fields(ui: &mut Ui, id: Id, format: Format, state: &mut State) {
    match format {
        Format::Hex => hex_field(ui, id.with("hex"), state),
        Format::Rgb => {
            let mut rgb = state.rgb.map(f32::from);
            let names = [
                ("R", crate::fl!("color-red")),
                ("G", crate::fl!("color-green")),
                ("B", crate::fl!("color-blue")),
            ];
            if numbers(ui, &mut rgb, &names, &[255.0; 3]) {
                state.set_rgb(rgb.map(|c| c as u8));
            }
        }
        Format::Hsv => {
            let scale = [360.0, 100.0, 100.0];
            let mut hsv: [f32; 3] = std::array::from_fn(|i| state.hsv[i] * scale[i]);
            let names = [
                ("H", crate::fl!("color-hue")),
                ("S", crate::fl!("color-saturation")),
                ("V", crate::fl!("color-value")),
            ];
            if numbers(ui, &mut hsv, &names, &scale) {
                state.set_hsv(std::array::from_fn(|i| hsv[i] / scale[i]));
            }
        }
        Format::Cmyk => {
            let mut cmyk = state.cmyk.map(|c| c * 100.0);
            let names = [
                ("C", crate::fl!("color-cyan")),
                ("M", crate::fl!("color-magenta")),
                ("Y", crate::fl!("color-yellow")),
                ("K", crate::fl!("color-black")),
            ];
            if numbers(ui, &mut cmyk, &names, &[100.0; 4]) {
                state.set_cmyk(cmyk.map(|c| c / 100.0));
            }
        }
    }
}

/// A field a number, sharing the width, each dragged or typed in whole numbers. True when one was
/// changed; the others keep their fractions.
fn numbers<const N: usize>(
    ui: &mut Ui,
    values: &mut [f32; N],
    names: &[(&str, String); N],
    most: &[f32; N],
) -> bool {
    let width = (WIDTH - (N - 1) as f32 * GAP) / N as f32;
    let height = ui.spacing().interact_size.y;
    let mut changed = false;
    for ((value, (letter, name)), most) in values.iter_mut().zip(names).zip(most) {
        let mut whole = value.round() as i32;
        let field = DragValue::new(&mut whole)
            .range(0..=*most as i32)
            .prefix(format!("{letter} "));
        if ui
            .add_sized(vec2(width, height), field)
            .on_hover_text(name)
            .changed()
        {
            *value = whole as f32;
            changed = true;
        }
    }
    changed
}

/// The hex field: six digits take effect as they're typed or pasted, three on Enter or on leaving.
/// Text that isn't a colour is shown in the error colour, and dropped on leaving.
fn hex_field(ui: &mut Ui, id: Id, state: &mut State) {
    let mut text = state.typing.take().unwrap_or_else(|| hex_of(state.rgb));
    let wrong = parse_hex(&text, true).is_none();
    let error = wrong.then(|| ui.visuals().error_fg_color);
    let edit: TextEdit<'_> = crate::dialog::text_edit(ui, &mut text)
        .id(id)
        .char_limit(9)
        .text_color_opt(error)
        .desired_width(f32::INFINITY);
    let mut output = edit.show(ui);
    let response = output.response.response.clone();
    if response.gained_focus() {
        // All of it, so typing or pasting replaces the colour.
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(text.chars().count()),
        );
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), id);
    }
    if response.changed()
        && let Some(rgb) = parse_hex(&text, false)
    {
        state.set_rgb(rgb);
    }
    if response.lost_focus()
        && !ui.input(|i| i.key_pressed(egui::Key::Escape))
        && let Some(rgb) = parse_hex(&text, true)
    {
        state.set_rgb(rgb);
    }
    if response.has_focus() {
        state.typing = Some(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput};

    /// One frame of a picker alone at the top left, given `events`; whether it changed the colour.
    fn frame(ctx: &egui::Context, color: &mut Color32, events: Vec<Event>) -> bool {
        let input = RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
            ..Default::default()
        };
        let mut changed = false;
        let _ = ctx.run_ui(input, |ui| changed = picker(ui, color).changed());
        changed
    }

    /// Presses and releases at `at`; whether the colour changed.
    fn click(ctx: &egui::Context, color: &mut Color32, at: Pos2) -> bool {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut changed = frame(ctx, color, vec![Event::PointerMoved(at)]);
        changed |= frame(ctx, color, vec![button(true)]);
        changed | frame(ctx, color, vec![button(false)])
    }

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    const FIELD: Pos2 = pos2(100.0, SQUARE + GAP + 24.0 + GAP + 12.0);

    #[test]
    fn hex_is_read_with_or_without_the_hash() {
        assert_eq!(parse_hex("#61916a", false), Some([0x61, 0x91, 0x6a]));
        assert_eq!(parse_hex(" 61916A ", false), Some([0x61, 0x91, 0x6a]));
        assert_eq!(parse_hex("#f80", true), Some([0xff, 0x88, 0x00]));
        assert_eq!(parse_hex("#f80", false), None);
        for wrong in ["", "#", "#12345", "#1234567", "#61916g", "+1+2+3", "ééé"] {
            assert_eq!(parse_hex(wrong, true), None, "{wrong}");
        }
        assert_eq!(hex_of([0x61, 0x91, 0x6a]), "#61916A");
    }

    #[test]
    fn hsv_and_cmyk_are_the_usual_ones() {
        let state = State::new([97, 145, 106]);
        let [h, s, v] = state.hsv;
        assert_eq!(
            [h * 360.0, s * 100.0, v * 100.0].map(f32::round),
            [131.0, 33.0, 57.0]
        );
        let cmyk = state.cmyk.map(|c| (c * 100.0).round());
        assert_eq!(cmyk, [33.0, 0.0, 27.0, 43.0]);
    }

    #[test]
    fn what_was_set_is_kept_through_grey_and_black() {
        let mut state = State::new([255, 0, 0]);
        state.set_hsv([0.5, 1.0, 1.0]);
        state.set_rgb([128, 128, 128]);
        assert_eq!(state.hsv[0], 0.5, "grey keeps the hue");
        state.set_cmyk([0.2, 0.4, 0.6, 1.0]);
        assert_eq!(state.rgb, [0, 0, 0]);
        assert_eq!(state.cmyk, [0.2, 0.4, 0.6, 1.0]);
        state.set_rgb([0, 0, 0]);
        assert_eq!(state.cmyk, [0.2, 0.4, 0.6, 1.0]);
    }

    #[test]
    fn a_click_in_the_square_picks_and_only_looking_does_not() {
        let ctx = egui::Context::default();
        let mut color = Color32::from_rgb(10, 200, 30);
        assert!(!frame(&ctx, &mut color, vec![]));
        assert_eq!(color, Color32::from_rgb(10, 200, 30));
        // The bottom left is black.
        assert!(click(&ctx, &mut color, pos2(1.0, SQUARE)));
        assert_eq!(color, Color32::BLACK);
        // The top right is the hue at its fullest, the hue kept through black.
        assert!(click(&ctx, &mut color, pos2(WIDTH - 0.5, 0.5)));
        let [r, g, b, _] = color.to_array();
        assert!(g > 250 && r < 5 && b < 40, "{color:?}");
    }

    #[test]
    fn a_click_on_the_hue_bar_changes_the_hue() {
        let ctx = egui::Context::default();
        let mut color = Color32::from_rgb(255, 0, 0);
        frame(&ctx, &mut color, vec![]);
        let third = pos2(HUE_LEFT + (WIDTH - HUE_LEFT) / 3.0, SQUARE + GAP + 12.0);
        assert!(click(&ctx, &mut color, third));
        let [r, g, b, _] = color.to_array();
        assert!(g == 255 && r < 6 && b == 0, "{color:?}");
    }

    #[test]
    fn hex_typed_over_the_colour_takes_effect() {
        let ctx = egui::Context::default();
        let mut color = Color32::from_rgb(255, 0, 0);
        frame(&ctx, &mut color, vec![]);
        click(&ctx, &mut color, FIELD);
        // Clicking selected it all, so this replaces it.
        assert!(frame(
            &ctx,
            &mut color,
            vec![Event::Paste("#61916a".into())]
        ));
        assert_eq!(color, Color32::from_rgb(0x61, 0x91, 0x6a));
    }

    #[test]
    fn three_digits_wait_for_enter_and_nonsense_is_dropped() {
        let ctx = egui::Context::default();
        let mut color = Color32::from_rgb(255, 0, 0);
        frame(&ctx, &mut color, vec![]);
        click(&ctx, &mut color, FIELD);
        assert!(!frame(&ctx, &mut color, vec![Event::Text("0f8".into())]));
        assert!(frame(&ctx, &mut color, vec![key(Key::Enter)]));
        assert_eq!(color, Color32::from_rgb(0x00, 0xff, 0x88));
        click(&ctx, &mut color, FIELD);
        assert!(!frame(&ctx, &mut color, vec![Event::Text("zz".into())]));
        assert!(!frame(&ctx, &mut color, vec![key(Key::Enter)]));
        assert_eq!(color, Color32::from_rgb(0x00, 0xff, 0x88));
    }

    #[test]
    fn alpha_is_kept() {
        let ctx = egui::Context::default();
        let mut color = Color32::from_rgba_unmultiplied(255, 0, 0, 128);
        frame(&ctx, &mut color, vec![]);
        click(&ctx, &mut color, FIELD);
        frame(&ctx, &mut color, vec![Event::Paste("#0000ff".into())]);
        assert_eq!(color, Color32::from_rgba_unmultiplied(0, 0, 255, 128));
    }
}
