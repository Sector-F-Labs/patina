# 0039. A skin can follow the desktop's style with a `[dark]` face; Adwaita is built in with one

Date: 2026-12-14

## Status

Accepted

## Context

The Patina desktop was to ship an Adwaita skin, as close to GNOME's look as a skin can be, so
Patina apps sit beside GTK 4 apps without a seam. Adwaita is two palettes: libadwaita switches
between light and dark with the desktop's `color-scheme`, which the desktop's menu and Settings set
(the desktop's ADR-0087 and ADR-0105). A skin fixed its `base`, and only Default, which is stock
egui, followed the desktop.

Two skins, Adwaita and Adwaita Dark, would have needed no format change, but choosing the style
would no longer change the Patina apps: the user would have to change the skin as well, which is
the seam the skin is meant to remove.

## Decision

- A skin may have a `[dark]` section, holding `colors`, `controls` and `window` as the top level
  does. A skin with one follows the desktop: its top-level sections are the light face, `[dark]`'s
  the dark one, and `base` is ignored. Each section given replaces the whole light section, so
  what a face shows is read from one place; a section left out is the light face's.
- `Skin::apply` puts the two faces in egui's two theme slots with `ThemePreference::System`,
  as Default does, and `follows_desktop` is true, so the apps and desktop pieces that already
  watch the desktop's style for Default (`patina::appearance::watch`) do so for these skins too.
- `visuals` and `frame_style` choose the face by the visuals they're given (`dark_mode`), so the
  callers that pass `Visuals::dark()` or the live visuals get the right face without changes.
- Adwaita is built in, with libadwaita's named colours (its CSS variables page, version 1.11).
  Where libadwaita mixes the text colour into the background (dim text, borders, buttons at 10, 15
  and 30%), the mix is worked out over the window background, as skin colours are solid. The
  accent is libadwaita's default blue; the user's GNOME accent colour isn't read.

## Consequences

- Choosing Light or Dark on the desktop now changes the Patina apps in Adwaita with the GTK ones.
- A built-in is in every Patina app, not only the desktop's pieces; Adwaita is useful in all of
  them, and nothing about it is the desktop's.
- The skin builder edits one face; a `[dark]` section in a skin it opens isn't shown there.
- Following GNOME's accent colour setting would need the skin to read it at run time; revisit if
  Adwaita users ask for it.
