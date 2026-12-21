# 0047. A colour picker of Patina's own, compact, with hex

Date: 2026-12-21

## Status

Proposed

## Context

egui's colour picker edits RGB (and its own HSV square) with no hex field, so an app that needs
hex has to add one under it, as Draw does, where it looks tacked on
([issue #5](https://github.com/Sector-F-Labs/patina/issues/5)). The issue points at the search
engines' pickers, which show hex, RGB, HSV and CMYK at once, and asks for something more compact.

Adding a hex field to egui's picker was the other option. It keeps egui's size and its unlabelled
format toggle, and the field still sits outside the picker.

## Decision

`patina::color`, with no feature:

- `color::picker(ui, &mut color32)`, 224 px wide: a saturation and value square, the colour beside
  a hue bar, one row of fields, and Hex, RGB, HSV and CMYK to choose what the row shows. All four
  are had without showing them at once.
- `color::button(ui, &mut color32)`: a swatch that opens the picker in a popup.
- The hex field takes six digits as they're typed or pasted, and three on Enter or on leaving,
  with or without the `#`.
- The format chosen is the same in every picker while the app runs. It isn't saved.
- The picker edits red, green and blue. A colour's alpha is kept.
- HSV is the usual one, of the sRGB values, not egui's `Hsva`, which is linear: the numbers match
  other programs'. CMYK is the plain conversion, with no colour profile.

## Consequences

- Draw can drop its own hex field.
- There is no alpha control, no eyedropper and no saved swatches until an app needs them.
- The CMYK numbers are not print colours.
- The square and hue bar take the pointer only; from the keyboard, a colour is typed into the
  fields.

## Revisit if

- egui's picker gains a hex field and can be made this small.
- An app needs alpha.
