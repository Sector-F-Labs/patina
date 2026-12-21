# Patina

Patina is the shared window frame, components and design language of a family of
[egui](https://github.com/emilk/egui) desktop apps. [Photograph](https://github.com/divanvisagie/Photograph)
and [UnAmp](https://github.com/divanvisagie/UnAmp) are the first.

You can skin each app completely differently. What they share is how they behave: one window
frame, one skin format and one set of rules. It's unity in variety, the way a terrace of
identical houses painted in different colours is beautiful: the structure stays, the skin varies. See [docs/design.md](docs/design.md).

![The Patina gallery](docs/gallery-everforest.png)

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

egui has no web view; Patina has one. `patina::webview` puts a real web page in an egui window:
Chromium's engine (CEF) draws it offscreen into a texture, and the mouse and keyboard are forwarded
to it, with selection, the clipboard and a right-click menu. The window stays the app's own, with
Patina's frame, so a web app can sit in a tab beside native ones. See
[ADR-0041](docs/adr/0041-a-web-page-is-a-widget-chromium-drawn-into-a-texture.md).

| Module | Feature | What it is |
| :-- | :-- | :-- |
| `webview` | `webview` | A web page as a widget: Chromium drawn into an egui texture, input forwarded, links to other sites sent to the browser. The app ships `libcef.so` beside its binary. [ADR-0041](docs/adr/0041-a-web-page-is-a-widget-chromium-drawn-into-a-texture.md) |
| `frame` | | The app's own window frame: a header bar, minimise, maximise and close, resize edges and rounded corners, with moving and resizing left to the compositor. |
| `tabs` | | Tabs in the title bar in place of the window title, with Ctrl+T, Ctrl+W, Ctrl+PageUp/PageDown and Alt+1–9. They can be closable, movable, launchers, busy or icons. The app owns them and applies the `TabAction`s. |
| `menu` | | Menus as data (`Menus`, `Entry`): shortcuts, checks, radios and submenus, drawn in the title bar, or on macOS in the menu bar. `menu::context` opens a context menu in the same style. [ADR-0036](docs/adr/0036-menus-are-data-drawn-by-the-platform.md) |
| `skin` | | Skins in one format every app reads, with app sections and a skins folder per app. Built in: Default, Adwaita, Catppuccin Mocha, Dark Orange, Everforest Dark, Rosé Pine Dawn and Steam Classic. See [docs/skinning.md](docs/skinning.md). |
| `appearance` | | Follows the desktop's light or dark setting through the XDG portal. |
| `dialog` | | Buttons and text inputs a title bar button's size (24 px), a primary button in the accent, and a shortcut hint shown in an empty input. |
| `dropdown` | | A drop-down a button's height, which lines up with the buttons and labels beside it, its list in the menus' style. [ADR-0044](docs/adr/0044-a-drop-down-of-patina-s-own.md) |
| `pill` | | For a login, a setup's steps or a password dialog: a 46 px rounded input that keeps no copies of a password, its round send button, pill buttons, a round close cross, and the shake for a refused password. [ADR-0043](docs/adr/0043-pills-are-a-large-input-and-buttons-for-few-controls.md) |
| `tree` | | A sidebar folder tree, with files and dotfiles if asked for, a filter box and a right-click menu per row. It lists folders on worker threads, so a slow network share never blocks the window. |
| `markdown` | `markdown` | Markdown shown as Notebook shows it, with no syntax on screen: an `Editor` that edits in place or, read-only, only shows. Tables, highlighted code and images. [ADR-0015](docs/adr/0015-markdown-from-notebook.md) |
| `highlight` | `highlight` | Syntax highlighting a line at a time, kept between edits, so a long file never stalls typing; `layout_job` for a block of code. [ADR-0027](docs/adr/0027-one-highlighter-for-every-app.md) |
| `emoji` | `emoji` | Colour emoji, which egui can't draw, as images from Noto Color Emoji. The app brings the 10 MB font (`patina-emoji-font` from git). [ADR-0031](docs/adr/0031-colour-emoji-from-teleprinter.md) |
| `fallback` | `fallback` | Characters the app's fonts lack (runes, Georgian, Amharic, CJK…) drawn from the system's fonts. [ADR-0038](docs/adr/0038-characters-the-app-s-fonts-lack-come-from-the-system-s.md) |
| `i18n` | | The app's words in Fluent files, in the desktop's language: `i18n!()` loads them and `fl!("id")` looks one up, checked when it compiles. [ADR-0037](docs/adr/0037-wording-lives-in-fluent-files.md) |
| `kinetic` | | A touchpad flick keeps scrolling after the fingers lift, as on macOS. [ADR-0019](docs/adr/0019-kinetic-scrolling-on-a-touchpad.md) |
| `ime` | | Stops an idle input method keeping the window repainting at full speed on GNOME's Wayland. |
| `open` | | Opens a file or folder in the desktop's app for it, and a link in the user's browser. |

The gallery (`make gallery`) shows every one of them; the web view has a tab of its own.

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
