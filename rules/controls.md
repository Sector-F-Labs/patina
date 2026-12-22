# Controls and their sizes

- **Nothing clickable is smaller than 24×24 px**
  ([ADR-0022](../docs/adr/0022-clickable-elements-are-at-least-24-px.md)): buttons, checkboxes,
  icons that act. A menu's items are the exception (see [menus.md](menus.md)). Text that's only
  read can be any size. Where egui's default is smaller, give the widget more room rather than
  shrink the target.
- **Buttons are the title bar's size by default:** `Skin::apply` sets `button_padding` to 10 by 5,
  so a button is about 24 px high. A skin can set `[controls] button_padding`; `[4, 1]` gives
  egui's size back ([ADR-0035](../docs/adr/0035-buttons-are-a-title-bar-buttons-size-by-default.md)).
- **A row of buttons in a dialog, panel or popup is the title bar's size**
  ([ADR-0032](../docs/adr/0032-dialog-buttons-are-the-title-bar-s-size.md)): 24 px high, 8 px
  apart. Call `patina::dialog::buttons(ui)` first inside a right-to-left layout, then
  `patina::dialog::primary(ui, "Save")` for the button Enter presses (rightmost), then the others.
- **Single-line text inputs are a button's size:** `dialog::text_edit(ui, &mut text)` in place of
  `egui::TextEdit::singleline`. Skins adjust it with `input_padding` and `input_height`
  ([ADR-0034](../docs/adr/0034-text-inputs-are-a-buttons-size.md)).
- **A choice from a list is `patina::dropdown`,** a button's height, its list in the menu style
  ([ADR-0044](../docs/adr/0044-a-drop-down-of-patina-s-own.md)).
- **A colour is picked with `patina::color`,** not egui's picker, which has no hex: `color::button`,
  a swatch that opens it, or `color::picker` in a sidebar or dialog
  ([ADR-0047](../docs/adr/0047-a-compact-colour-picker-with-hex.md)).
- **A screen of a few big controls uses pills:** a login, a lock screen, a setup's steps, a
  password dialog. `patina::pill`'s fields and buttons are 46 px high and round-ended; everywhere
  else controls stay 24 px. A password dialog is a field, its send button and `pill::close`, with
  no Cancel or Authenticate
  ([ADR-0043](../docs/adr/0043-pills-are-a-large-input-and-buttons-for-few-controls.md)).
- **Nothing moves under the pointer.** A hovered or pressed control keeps its size and its text
  stays put, in every skin. `Skin::apply` sees to it, but code that changes a control's
  `bg_stroke` afterwards has to call `patina::skin::steady_controls(ui)` (or `steady_visuals`)
  again ([egui-pitfalls.md](../docs/egui-pitfalls.md)). Test it by hovering in every
  `skin::BUILT_IN`, as `src/menu/mod.rs` does: a skin without borders doesn't show it.
