# Patina

Patina is the shared window frame, components and design language of a family of
[egui](https://github.com/emilk/egui) desktop apps. [Photograph](https://github.com/divanvisagie/Photograph)
and [UnAmp](https://github.com/divanvisagie/UnAmp) are the first.

You can skin each app completely differently. What they share is how they behave: one window
frame, one skin format and one set of rules. It's unity in variety, the way a terrace of
identical houses painted in different colours is beautiful: the structure stays, the skin varies. See [docs/design.md](docs/design.md).

![The Patina gallery](docs/gallery-dark.png)

## Use

```toml
[dependencies]
patina-ui = "0.1"
```

```rust
use patina::frame::{self, FrameStyle, TitleBar};

let style = FrameStyle::from_visuals(ui.visuals());
let radius = frame::corner_radius(ui.ctx(), style.radius);
egui::Panel::top("header")
    .frame(frame::header_frame(ui.style(), &style, radius))
    .show(ui, |ui| {
        TitleBar::new("My App", &style).show(ui, |ui| { /* left */ }, |ui| { /* right */ });
    });
```

The full wiring is in [`src/frame.rs`](src/frame.rs) and [`examples/gallery.rs`](examples/gallery.rs).
It covers the viewport, clear colour, edges and input hook.

Patina re-exports `egui`, and an app has to use the same egui version.

## Components

- **`frame`**: the app's own window frame, with a header bar, minimise/maximise/close buttons, resize
  edges and rounded corners. Moving and resizing go to the compositor.
- **`appearance`**: follows the desktop's light/dark setting through the XDG portal.
- **`skin`**: skins in the suite format, which every app reads, with app sections, a skins
  folder per app (`skin::app_dir`) and the built-ins Dark Orange, Calendar, Notebook and Steam Classic. See [docs/skinning.md](docs/skinning.md).
- **`tabs`**: tabs in the title bar after the menus, in place of the window title: each square and the
  bar's full height, the shown one joined to the panel below, with a close cross on hover and `+` (each optional: `closable`, `new_tab`), and
  Ctrl+T, Ctrl+W (Ctrl+Shift+T and W in a terminal, `terminal_keys`), Ctrl+PageUp/PageDown and Alt+1 to Alt+9. The app owns the tabs and applies the
  `TabAction`s. Tabs can be dragged into another order (`movable`), and some can be launchers,
  faded icons for something not open (`launchers`).
- **`tree`**: a sidebar folder tree that lists folders, and with `files(true)` their files, on
  worker threads, so slow network shares never block the UI.
- **`i18n`**: the words an app shows, in Fluent files beside its code (`i18n/en-GB/<package>.ftl`),
  translated by adding a folder per language. `patina::i18n!()` loads them in the desktop's
  language and `patina::fl!("id")` looks one up, checked against the English file when it
  compiles. Patina's own frame, tabs, tree and markdown editor use it. See
  [ADR-0037](docs/adr/0037-wording-lives-in-fluent-files.md).
- **`ime`**: `drop_repeated_preedits`, for `App::raw_input_hook`. Without it, a focused text field
  on GNOME's Wayland keeps the window repainting at full speed.
- **`dropdown`**: a drop-down a button's height, so it lines up beside buttons and labels, its list
  in the menus' style: `Dropdown` for any list, `dropdown::choose` for a choice of names. See
  [ADR-0044](docs/adr/0044-a-drop-down-of-patina-s-own.md).
- **`pill`**: for a screen of a few big controls, a login or a setup's steps: `pill::Field`, a
  46 px rounded input with dots for a password and no undo history to keep copies of one;
  `pill::send`, the round arrow at its end, a spinner while busy; and `pill::button`, a button its
  size in the accent or the error colour; `pill::shake` for a refused one. A password dialog is
  a field and its send button at the dialog's width, and `pill::close`, a round cross, in its
  corner: no Cancel or Authenticate. See
  [ADR-0043](docs/adr/0043-pills-are-a-large-input-and-buttons-for-few-controls.md).
- **`emoji`** (cargo feature `emoji`): colour emoji, which egui can't draw, as images from Noto Color
  Emoji: `emoji::label(ui, text)` for text with emoji in it, `emoji::runs` and `emoji::paint` for a
  widget that lays its own text out. The 10 MB font is not in this crate (crates.io's size limit):
  give it a Noto Color Emoji (CBDT build) once at start-up, with `emoji::install(bytes)` or
  `emoji::install_file(path)`: yours, bundled or chosen by the user. Patina doesn't look for one.
  (Sector F's apps use the `patina-emoji-font` git crate.) See
  [ADR-0031](docs/adr/0031-colour-emoji-from-teleprinter.md).
- **`markdown`** (cargo feature `markdown`): markdown shown as Notebook shows it, with no syntax
  on screen: an `Editor` that edits in place or, read-only, only shows, selects and hands clicked
  links to the app; tables, highlighted code and images; and `embeds::code_file` for a whole
  source file. Call `markdown::install` once for its fonts and image loaders. See
  [ADR-0015](docs/adr/0015-markdown-from-notebook.md).
- **`open`**: `open::path` opens a file or folder in the desktop's app for it (`xdg-open` on
  Linux), so "Open skins folder" lands in the file manager. egui's `open_url` would send a
  `file://` URL to the web browser.

Known problems and what's understood about them are in [docs/known-issues.md](docs/known-issues.md).
Traps any egui app can fall into, such as burning a core while idle, are in
[docs/egui-pitfalls.md](docs/egui-pitfalls.md).

## Build an app with an agent

You can build a Patina app by hand; nothing here needs an agent. But the framework is made to
make working with one easy: the components, the skin format and the frame are small and
documented, and the repository carries a skill that tells a coding agent how to build a Patina
app, with templates that compile. To set it up, paste this into your agent:

> Clone https://github.com/Sector-F-Labs/patina, read its README and
> `skills/patina-app/SKILL.md`, install that skill for me, and then make a new Patina
> app called *name* that does *what you want*. Run it and look at a screenshot before you
> tell me it's done.

The agent needs Rust (1.85 or newer), `make` and, on Linux, eframe's system libraries. With no
display, it can take screenshots under `xvfb-run`. To keep the skill for every project, copy
`skills/patina-app` to wherever your agent keeps its skills; the agent can do it when you ask.

## Develop

```sh
make              # list targets
make gallery      # every component on one screen
make test         # tests
make check        # tests and clippy
make screenshot   # docs/gallery-*.png
```

What changed in each version, and what an app has to change to take it, is in
[CHANGELOG.md](CHANGELOG.md). Add to its Unreleased section in the same commit as the change.

Decisions are recorded as ADRs in [docs/adr](docs/adr/README.md), and we recommend the same for
every Patina app.

## License

BSD-3-Clause
