# Patina skins

Every Patina app can be skinned with the same TOML files, in the **suite skin format**, version 1.
The format began as UnAmp's skins (UnAmp ADR-0024) and moved here in
[ADR-0004](adr/0004-skins-in-patina.md).

- **Shared sections:** `[colors]`, `[controls]` and `[window]` mean the same in every app, and
  Patina applies them.
- **App sections:** each app's own parts go under `[app.<name>]`, e.g. `[app.unamp]`. An app reads
  only its own section and skips the others.
- **Forward-compatible:** a file written for a newer version of the format still loads, with a
  warning.

![Dark Orange in the gallery](gallery-dark-orange.png)

## Which skins an app offers

| Skin | Where | What |
|---|---|---|
| **Default** | Built in, no file | Stock egui, following the desktop's light/dark setting |
| **Adwaita** | Patina's [`skins/adwaita.toml`](../skins/adwaita.toml), in every app | GNOME's libadwaita colours, light or dark as the desktop's style is, to sit beside GTK 4 apps |
| **Dark Orange** | Patina's [`skins/dark-orange.toml`](../skins/dark-orange.toml), in every app | Yaru-style dark greys and Ubuntu orange, the look Photograph was built in |
| **Catppuccin Mocha** | Patina's [`skins/catppuccin-mocha.toml`](../skins/catppuccin-mocha.toml), in every app | Catppuccin's darkest flavour: blue-violet darks, a pastel mauve accent |
| **Ink** | Patina's [`skins/ink.toml`](../skins/ink.toml), in every app | Only white and black, for e-ink displays: outlined not grey, a white title bar, the shown tab and selection black, code uncoloured, square corners, no shadows |
| **Everforest Dark** | Patina's [`skins/everforest-dark.toml`](../skins/everforest-dark.toml), in every app | The Everforest palette: soft green-tinted dark greys, a muted green accent |
| **Rosé Pine Dawn** | Patina's [`skins/rose-pine-dawn.toml`](../skins/rose-pine-dawn.toml), in every app | Rosé Pine's light variant: warm parchment, a pine-blue accent |
| **Steam Classic** | Patina's [`skins/steam-classic.toml`](../skins/steam-classic.toml), in every app | The olive-green VGUI look of the 2003–2008 Steam client, square corners; its comments document the format |
| An app's built-ins | Compiled into that app | Anything only that app should offer |
| Yours | The app's own folder, `~/.config/<app>/skins/*.toml` (`~/.config/notebook/skins`, say) | Anything; copy a file into another app's folder to use it there too |

A skin with the same `name` as one listed before it **replaces** it. That's how you customise a
built-in: copy it into your folder (apps offer "Copy built-in skins to folder", which never
overwrites) and edit your copy. Delete the copy to go back to the built-in.

Problems are shown in the app's status bar, with the details on hover:

- A bad value, such as `text = "green"`, is an error, and that skin is skipped.
- An unknown key is listed, but the skin still loads. A misspelt `bakground` gets caught this way
  without breaking anything.

## Writing a skin

A skin varies the look, never the layout or behaviour: that's what keeps Patina apps recognisable
however they're skinned (see *Unity in variety* in [design.md](design.md)). Within a skin, vary
one thing boldly and keep the rest calm: unusual shapes with a narrow palette, or a bold palette
on the stock shapes.

Every key except `format` and `name` is optional. **Any colour you leave out keeps egui's
default** for the `base` skin, so a skin can be as small as this:

```toml
format = 1
name = "Just Purple"
base = "dark"

[colors]
accent = "#8A2BE2"
```

Colours are `"#RRGGBB"` or `"#RRGGBBAA"`. Use [Dark Orange](../skins/dark-orange.toml) as a full
example.

### Top-level keys

| Key | Type | Meaning |
|---|---|---|
| `format` | integer, **required** | Skin format version: `1`. A file without it is UnAmp's old skin format and is rejected. |
| `name` | string, **required** | Name in the app's skin menu. Matching a built-in's name replaces it. |
| `author` | string | Shown in the skin menu. |
| `base` | `"dark"` or `"light"` | The egui theme (light or dark) the skin starts from. A skin fixes it, unless it has a `[dark]` section; Default follows the desktop. |
| `corner_radius` | integer (px) | Rounding of panels, menus and controls. `0` is square. Also the main window's corners, unless `[window] corner_radius` is set. |
| `shadows` | bool | `false` removes window and popup shadows. |
| `monochrome` | bool | `true` draws highlighted code in the text colour, keeping its italics and underlines, for displays without colour. |

### `[colors]`: the base palette

| Key | Used for |
|---|---|
| `background` | Panels, and the windows inside the app |
| `surface` | Inset areas: text fields, lists, slider tracks |
| `surface_alt` | Alternate rows in lists |
| `border` | Outlines of windows and panels (and of controls, unless `[controls] border` is set) |
| `text` | Normal text |
| `text_strong` | Headings (and text on hovered controls, unless `[controls] text_hover` is set) |
| `text_weak` | Secondary labels (section headings, counts, status) |
| `accent` | Selection, slider fill, toggles that are on |
| `accent_text` | Text drawn on top of `accent` (e.g. a selected item) |
| `link` | Links, and the current item in lists |
| `warning` | Warnings |
| `error` | Error messages |

### `[controls]`: buttons, sliders, checkboxes, drop-downs

| Key | Used for |
|---|---|
| `background` | A control at rest |
| `hover` | Under the mouse |
| `pressed` | While pressed |
| `text` | Text and icons on controls (defaults to `colors.text`) |
| `text_hover` | Text on hovered or pressed controls (defaults to `colors.text_strong`) |
| `text_pressed` | Text on a pressed control (defaults to `text_hover`) |
| `track` | Slider rail (defaults to `colors.surface`); egui cannot outline it, so a skin with a page-coloured surface sets this |
| `border` | Control outlines (defaults to `colors.border`) |
| `input_padding` | Padding inside text inputs, `[across, down]` in px, 0 to 24 (default `[10, 5]`, a button's) |
| `input_height` | Least height of a text input in px, 16 to 64 (default 24, a button's) |
| `button_padding` | Padding inside buttons, drop-downs, drag values and selectable labels, `[across, down]` in px, 0 to 24 (default `[10, 5]`, the title bar's; `[4, 1]` is egui's) |

egui draws buttons with one fill and slider/checkbox tracks with another. Tracks at rest use
`colors.surface`, so they stay visible when `controls.background` matches `colors.background`.

### `[window]`: the app's own frame

Every Patina app draws its own title bar and window edge (`patina::frame`).

| Key | Used for |
|---|---|
| `title_bar` | The title bar's background (defaults to `colors.background`) |
| `title_text` | The window title (defaults to `colors.text`) |
| `border` | The one-pixel window edge (defaults to `colors.border`) |
| `corner_radius` | The window's corners, in px. Defaults to the top-level `corner_radius`, else 15. Square while maximised. |

When `title_bar` differs from `colors.background`, the bar's own menus and buttons are drawn in
`title_text`, with `[window.controls]` hover and pressed fills, so they read on the bar's colour.
Their menus open in the skin's normal colours.

### `[bar]`: the desktop bar

| Key | Used for |
|---|---|
| `corner_radius` | The corners of the bar's islands and of the desktop's menus and popups, in px; `0` is square. The compositor's `[gaps] radius` when unset. |

### `[window.controls]`: minimise, maximise, close

These are skinned separately from `[controls]`, so the window buttons can look like a title bar's
and not like the app's buttons. Each falls back to the matching control colour.

| Key | Used for |
|---|---|
| `icon` | The symbols at rest |
| `icon_hover` | The symbols under the mouse |
| `hover` | Background under the mouse |
| `pressed` | Background while pressed |
| `close_hover` | Close's background under the mouse (default red, `#c01c28`) |
| `close_icon_hover` | Close's symbol under the mouse (default white) |

### `[dark]`: a dark face, so the skin follows the desktop

A skin with a `[dark]` section is light or dark as the desktop's style is, as Default is. The
top-level `[colors]`, `[controls]` and `[window]` are its light face, and `base` is ignored.
`[dark.colors]`, `[dark.controls]` and `[dark.window]` (with `[dark.window.controls]`) are its
dark face, with the same keys. Each one given replaces the light face's whole section, so a key
left out of it is egui's dark default, not the light face's colour; a section left out is the
light face's. Rounding, shadows and `[bar]` are shared. Adwaita is the example.

### `[app.<name>]`: an app's own parts

Each app documents its own section. For example, UnAmp's `[app.unamp]` colours its spectrum
analyzer and time display (see UnAmp's `docs/skinning.md`).

## For app authors

```rust
use patina::skin::{self, Skin};

// Default, Patina's built-ins, the app's own, then the user's folder.
let built_ins = [skin::BUILT_IN, MY_BUILT_INS].concat();
let dirs: Vec<_> = skin::app_dir("myapp").into_iter().collect();  // ~/.config/myapp/skins
let (skins, errors) = skin::load_all(&built_ins, &dirs);

let chosen: &Skin = &skins[i];
chosen.apply(ctx);                                     // egui's visuals
let frame = chosen.frame_style(ui.visuals());          // every frame; Default's follow the desktop
let (mine, warnings) = chosen.app_section::<MySkin>("myapp")?;  // your [app.myapp]
```

Name your section after your app, and use role names for its keys, the way the shared sections
do.

To colour your parts in Patina's built-in skins, which don't have your section, lay an add-on over
each one that needs it. It's a TOML file in your app, naming the skin, with your section as a skin
has it:

```toml
# skins/everforest-dark.toml
skin = "Everforest Dark"

[app.myapp]
needle = "#E69875"
```

```rust
const ADD_ONS: &[(&str, &str)] =
    &[("everforest-dark.toml", include_str!("../skins/everforest-dark.toml"))];

let (mut skins, mut errors) = skin::load_all(&built_ins, &dirs);
errors.extend(skin::add_ons(&mut skins, ADD_ONS));     // app_section finds them from here on
```

An add-on only adds `[app.*]` sections: it can't change the shared ones, and a skin with its own
`[app.myapp]` keeps that, so a user's skin has the last word.

The gallery's Skin menu (`examples/gallery.rs`) is a complete example.
