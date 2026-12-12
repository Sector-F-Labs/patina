# 0038. Characters the app's fonts lack come from the system's fonts

Date: 2026-12-12

## Status

Proposed. Seen in Programmer on runify, a C program that turns Latin text into runes: every rune in
its sources and README was a box. The user asked for Unicode support to be improved, and for it to
work on every Linux, not one distribution's.

## Context

egui draws only from the fonts an app gives it. Patina's apps bundle a few (Ubuntu's for markdown,
Meslo for terminals, egui's defaults), which cover Latin, Greek, Cyrillic and some symbols. Anything
else is a box: runes, CJK, Arabic, Hebrew, Devanagari, Thai, most of the symbol blocks. Bundling a
font for every script would be hundreds of megabytes; the system already has fonts for the scripts
its user reads.

Colour emoji are a separate problem, solved by `patina::emoji` (ADR-0031): egui can't draw colour
glyphs, so emoji are painted as images.

Considered and ruled out:

- Asking fontconfig (`fc-match`, `fc-list :charset=`): Linux only, a program to run, and its output
  to parse.
- Loading every system font into egui at start-up: slow, and egui would hold every face's bytes.
- Bundling Noto for every script: far over crates.io's size limit, as the emoji font was.

## Decision

`patina::fallback` (feature `fallback`), with `fontdb`, which reads the system's fonts on Linux
(from fontconfig's configured folders, parsed in Rust), macOS and Windows:

- `fallback::cover(ctx, text)`: an app calls it with text as it's loaded or changes. Characters
  not yet looked at that the proportional or monospace family lacks go to a thread.
- The thread loads the system's font list once, finds which faces have the characters, and picks
  the fewest that cover them (each time the face with the most of what's left; upright and
  regular weight on a tie). Faces with no outlines (bitmap colour emoji) are skipped.
- Each face picked is added to every family at lowest priority, so the app's own fonts still win.
  Faces an app's later `set_fonts` drops are added again.
- `fallback::generation(ctx)` counts the faces added that egui has loaded, for an app's cache of
  laid-out text: counted from the fonts in use, since a galley laid out before they load is drawn
  from an atlas that's gone.

## Consequences

- Text with a new script shows boxes for a frame or two before its face is found; the first search
  pays for reading the system's font list (well under a second on a desktop).
- What shows depends on the fonts installed: a system with no runic font still shows boxes.
- Text an app doesn't pass to `cover` isn't covered: each app chooses where to call it (documents,
  file names, terminal output).
- The fallback face's size and baseline aren't matched to the app's font, so a line mixing scripts
  may sit a little unevenly.
- Revisit if egui gains system font fallback of its own, or an app needs per-family choices
  (a monospace face for code before a proportional one).
