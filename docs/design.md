# The Patina design language

Patina is how a family of egui desktop apps looks and behaves. Photograph and UnAmp are the first.
The idea comes from an older way of thinking about desktop apps: each app can be skinned until it
looks nothing like its siblings, yet they all keep the same rules. Patina is those rules, plus the
shared code that makes them easy to follow.

KDE and GNOME make their apps look alike. Patina only makes them behave alike, and leaves the
look to each app and its skins. It doesn't follow GNOME or any other desktop's look: a few
defaults (the 15 px window radius, the close button's red) were borrowed from GNOME as starting
points, and that's all.

![The gallery in light and dark](gallery-light.png)

## Principles

1. **Stock egui first.** With no skin chosen, an app uses egui's default `Style`, `Visuals` and
   fonts, following the desktop's light/dark setting. Only paint your own widget when egui has
   none, and then take its colours from the active `Visuals`.
2. **Skinnable all the way down.** Every colour an app paints must be reachable from its skin,
   including the window frame. A skin a user writes must never crash the app. Bad values are
   reported, and unknown keys are ignored with a warning.
3. **Unity in variety.** Beautiful towns hold some things constant and let others vary. A
   terrace of identical houses painted in different colours is lovely, and so is a street of
   differently shaped buildings in one stone. When everything is the same the street is dull,
   and when everything differs at once it's noise. The School of Life's
   [How to Make an Attractive City](https://www.youtube.com/watch?v=Hy4QjmKzF1c) makes the case
   for order and variety in balance. Thomas Sharp made the same point earlier as "unity in variety"
   ([*Town and Townscape*](https://researcharchive.ncl.ac.uk/sharp/galrev/tandt.html), 1968).
   Patina works the same way ([ADR-0007](adr/0007-unity-in-variety.md)):
   - **Constant:** the structure. That means the frame's layout, where things go, how they
     behave, and the skin format's shared sections.
   - **Varied:** the skin, meaning colour, rounding, shadows and each app's own section.
   - A skin may restyle anything, but never moves things or changes how they behave.
   - An app adds its own parts under its own skin section and code. It keeps the shared frame
     and menus where every Patina app has them.
   - Within one skin, don't vary everything at once. A skin that changes shapes, such as Steam
     Classic's square corners, holds to a narrow palette. A skin with a bold palette keeps the
     shapes calm.
4. **Feel native to the desktop.** Moving, resizing, snapping and tiling are left to the
   compositor, and the light/dark setting follows the XDG portal. Native means behaving well on
   the desktop, not copying its look. A system title bar is always available as a setting, in
   case the app's own frame misbehaves on someone's desktop.
5. **Never block the UI.** File and network I/O happen off the UI thread. A hung network share
   can slow a view down but must never freeze the window (see `tree`).
6. **Record decisions.** Every Patina app keeps ADRs ([ADR-0002](adr/0002-adrs-in-every-patina-app.md)).

## The rules

The concrete rules (where things go in the window, sizes, menus, skins, wording) are in
[rules/](../rules/README.md), one file per part of an app, so an agent can read the one it needs
and a person can find and change a rule in one place.

## Components

| Module | What | From |
|--------|------|------|
| `frame` | Own window frame: header bar, window buttons, edges, compositor hand-off | UnAmp, Photograph |
| `appearance` | Follow the desktop's light/dark setting (XDG portal) | UnAmp, Photograph |
| `skin` | Suite skin format: parse, apply to egui, frame colours, app sections, loading | UnAmp |
| `tree` | Lazily loaded sidebar folder tree, with files if asked | UnAmp, Programmer |
| `menu` | Menus' style, and context menus in it | Files, the Patina desktop |
| `highlight` | Syntax highlighting a line at a time, kept between edits | Text Editor |

Run `make gallery` to see each one. A component belongs in Patina when a second app wants it.
It may use only std, egui and small helper crates, never an app's own types
([ADR-0001](adr/0001-one-crate-for-the-suite.md)).
