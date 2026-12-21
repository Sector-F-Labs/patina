# 0043. Pills: a large input and buttons its size, for a screen of few controls

Date: 2026-12-21

## Status

Accepted. The user asked for the Sector F Linux greeter's and installer's large inputs and rounded
buttons to be in Patina.

## Context

Patina's controls are sized for dialogs, panels and popups: buttons and inputs 24 px high
(ADR-0032, ADR-0034, ADR-0035). A login, a lock screen or a setup's steps is a different screen: a
few controls in the middle of a large surface, where a 24 px button looks lost. The Sector F Linux
greeter (its ADR-0013) drew its own: a 46 px pill for each field, with a ring while it has the
keys, a blinking caret and dots for a password; a round arrow at the password's end, a spinner
while it's checked; and a pill button as big as a field, in the accent. Its installer copied the
button and added one in the error colour for erasing a disk, and patina-desktop's lock screen has
an older copy of the field. patina-desktop's password dialogs (polkit's and the keyring's) draw the
same field a little smaller, 396×44, to the dialog's width, with Patina's 24 px buttons beside it,
and each builds by hand a greyed Authenticate button for while nothing is typed; the greeter,
polkit's dialog and the lock screen each shake a refused field the same way. Patina's rule is
that a component a second app wants moves into Patina (ADR-0001); five have these.

## Decision

`patina::pill`, with no feature:

- `pill::Field`: text in a pill, `pill::SIZE` (340×46) by default. It isn't an egui `TextEdit`,
  whose undo history would keep copies of a password. The app passes the frame's events to
  `type_into` while the field has the keys and tells `show` whether it has them, so it decides how
  focus moves (the greeter walks its fields with Tab). Editing is at the end only: text,
  Backspace, and Ctrl+Backspace, Ctrl+U or Escape to clear. A secret is capped at 1024 bytes,
  kept in a buffer that size so it's never moved, and zeroed when cleared (`pill::wipe`). A
  `Tone` draws the ring as normal, wrong (the error colour) or busy (dimmed, no caret).
- `pill::send`: the round button over a field's right end (`send_rect`), an arrow, or a spinner
  while busy.
- `pill::button`: a pill button, a field's size or the size given, in the accent or the error
  colour (`pill::Look`). Greyed when not ready.
- `pill::close`: a round cross, 28 px, for a card's or a dialog's top right corner.
- `pill::shake`: how far to move a refused field, from the seconds since it was refused; it dies
  away over `pill::SHAKE` (0.45 s).
- A password dialog is the field and its send button at the dialog's width, and `pill::close` in
  its top right corner. The send button already sends, so there's no Authenticate button, and
  the cross cancels, so there's no Cancel: no words on buttons to translate. The user chose this
  over the 24 px Cancel and Authenticate the desktop's dialogs have; other dialogs keep those.

They're drawn from the visuals (`extreme_bg_color`, `selection`, `error_fg_color`), so a skin
restyles them. They're for screens built around a few big controls and password dialogs; other
dialogs and panels keep Patina's 24 px controls.

## Consequences

- The greeter, the installer, the lock screen and the polkit and keyring dialogs can use these in
  place of their copies.
- The gallery has a Pills section, with a password dialog.
- A field doesn't move a caret within the text, select or paste: a name or a password doesn't
  need it.

## Revisit if

- A pill field needs editing inside the text, selection or paste: then a non-secret field could
  be a styled `TextEdit`, and only a secret drawn this way.
