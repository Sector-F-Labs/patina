# 0044. A drop-down of Patina's own, a button's height, its list a menu

Date: 2026-12-21

## Status

Accepted. The user asked for Gainwire's drop-downs to be in Patina, as widgets.

## Context

Gainwire's bottom bar picks the input and output devices and the input channel with egui's
`ComboBox`. Under a skin's button padding (ADR-0035) a combo box doesn't line up with the labels
and buttons beside it: its button lays its text out from the top of the room it's given rather
than the middle, and it's measured differently from a button. Gainwire worked around it by
top-aligning the row and making each label as tall as a combo box by hand (its `CLAUDE.md` lists
this as a gotcha). Its list is a combo's own popup, not drawn in Patina's menu style (ADR-0023),
and wraps a long device name onto two lines.

## Decision

`patina::dropdown`, with no feature:

- `Dropdown::new(id_salt, text).width(w).show(ui, |ui| ...)`: a button showing what's chosen and a
  down arrow, measured as a button is, so it's a button's height to the pixel and lines up in a
  row with no adjusting. With a width, text too long is cut short with an ellipsis. The list the
  closure draws is a popup in `menu::style`, at least as wide as the button and wider for a long
  name, which it never wraps. A click on an item closes it.
- `dropdown::choose(ui, id_salt, &mut index, &names)`: the common case, a choice of names; as wide
  as the longest, so it doesn't change size with the choice; its response is `changed` when
  another is chosen.

It's drawn from the visuals (the widgets' fills, strokes and corner radius, `open` while the list
shows), so a skin restyles it as it does a button.

## Consequences

- Gainwire can drop its row workaround and use `dropdown` for its device and channel pickers;
  `markdown`'s code-block language picker is still a `ComboBox`.
- The gallery has a Drop-down row: a device with "System Default" and a separator, a channel, and
  a button beside them.
- egui's `ComboBox` features not copied (a custom icon, a height for the list, keyboard opening
  and arrows through the list) wait until an app needs them.

## Revisit if

- egui's `ComboBox` centres its text and measures as a button does: then this may be a thin
  wrapper giving the list Patina's menu style, or go.
