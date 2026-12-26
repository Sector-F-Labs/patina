# Skins and colour

Implemented by `patina::skin`. The format is documented in
[docs/skinning.md](../docs/skinning.md).

- **Stock egui first.** With no skin chosen, an app uses egui's default `Style`, `Visuals` and
  fonts, following the desktop's light/dark setting. Paint your own widget only where egui has
  none, and take its colours from the active `Visuals`.
- **Skinnable all the way down.** Every colour the app paints comes from the skin or the visuals,
  including the window frame. A skin a user writes never crashes the app: bad values are reported
  in the UI, and unknown keys are ignored with a warning.
- **A skin restyles, it never moves things or changes how they behave.** Within one skin, don't
  vary everything at once: a skin that changes shapes holds to a narrow palette, and one with a
  bold palette keeps the shapes calm ([ADR-0007](../docs/adr/0007-unity-in-variety.md)).
- **Same files in every app:** a `format` version, shared `[colors]`, `[controls]` and `[window]`
  sections, and one `[app.<bin>]` section per app, read with `skin.app_section::<T>("<bin>")`.
  An app colours its parts in Patina's built-in skins with add-ons, a file per skin laid over it by
  `skin::add_ons` ([ADR-0049](../docs/adr/0049-an-app-lays-add-ons-over-patina-s-skins.md)).
  Keys are named for a role (`surface`, `pressed`, `title_bar`), not for a widget or a feature.
  A skin may add a `[dark]` face to follow the desktop
  ([ADR-0039](../docs/adr/0039-a-skin-can-follow-the-desktop-s-style.md)).
- **An app's own look is a built-in skin in Patina,** not one compiled into the app. Add the
  `.toml` to Patina's `skins/` and `skin::BUILT_IN`, so every app offers it
  ([ADR-0005](../docs/adr/0005-app-skins-built-into-patina.md)).
- **Where skins come from:** Default (stock egui, following the desktop); Patina's built-ins
  (Adwaita, Catppuccin Mocha, Dark Orange, Everforest Dark, Ink, Rosé Pine Dawn, Steam Classic);
  and the user's, in the app's own `~/.config/<app>/skins/`
  ([ADR-0011](../docs/adr/0011-each-app-its-own-skins-folder.md)).
- **A home skin is optional.** An app may start in a skin that suits it (Photograph in Dark
  Orange); UnAmp has none and starts in Default. Whatever it starts in, it offers every skin.
- **The Skins menu is the same in every app**
  ([ADR-0017](../docs/adr/0017-the-skin-menu-holds-only-controls.md)): the skins (the user's as
  `Name — Author`, path on hover); Follow desktop, Light, Dark; then Reload skins, Copy built-in
  skins to folder and Open skins folder. Sentence case, as wide as its widest entry, and no
  messages in it.
- **Every built-in skin is readable:** 4.5:1 for text, links, warnings, errors, buttons and the
  title, 3:1 for dim text and window buttons (WCAG AA). The contrast test in `src/skin.rs`
  checks each face of each built-in, so a skin that drops below fails `make check`. Where a
  palette's own colour falls short, use the nearest one that passes and say so in the comment.
- **Text on the accent is drawn in `accent_text`,** never in its own colour: a selection, a
  selected item, a primary button. A highlight that leaves text in its own colour, such as a
  search match, is a weak tint of the accent, not the accent.
- **`Skin::apply` replaces the whole egui style.** Re-apply the app's own spacing after it.
- **Code blocks are filled with `extreme_bg_color`,** the text-field background; inline code in
  the markdown editor keeps `code_bg_color`
  ([ADR-0026](../docs/adr/0026-code-on-the-text-field-background.md)).
