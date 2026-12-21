---
name: patina-app
description: Build a native egui desktop app on Patina (the patina-ui crate), or change Patina itself. Use when asked to set up Patina, make or port a Patina app, or work on an app's title bar, skins, frame, Makefile, ADRs or screenshots.
---

# Building apps on Patina

Patina is a window frame, a skin format and a few components for egui desktop apps. Apps look
as different as their skins make them and behave alike. The crate is `patina-ui`, imported as
`patina`. Repository: <https://github.com/Sector-F-Labs/patina>.

## Get set up

1. Check the tools: `rustc --version` (edition 2024, so Rust 1.85 or newer), and on Linux a C
   compiler plus the Wayland/X11 development headers eframe needs. `make` is used for the
   targets below.
2. Clone Patina next to the app, to read it: `git clone https://github.com/Sector-F-Labs/patina`.
   Its source is the reference. Read these before designing anything visual:
   - `docs/design.md`, the design language, and `rules/`, its rules;
   - `docs/skinning.md`, the skin format and the built-in skins;
   - `examples/gallery.rs`, a complete app with every component and a Skin menu. Run it with
     `make gallery`;
   - `docs/egui-pitfalls.md` and `docs/known-issues.md`, before debugging a window that burns a
     core, freezes or won't take focus.
3. To have this skill in a new app's project, copy `skills/patina-app` from the clone into
   wherever your agent keeps skills, in the project or for every project.

Other apps built on Patina, to learn from: [Photograph](https://github.com/divanvisagie/Photograph),
[UnAmp](https://github.com/divanvisagie/UnAmp), [Teleprinter](https://github.com/Sector-F-Labs/teleprinter)
and [md-chat](https://github.com/Sector-F-Labs/md-chat).

## What Patina gives an app

- `frame`: the window frame, title bar, window buttons, resize edges and rounded corners.
- `skin`: skins in one format, built-ins, and a skins folder per app (`skin::app_dir`).
- `appearance`: follows the desktop's light/dark setting.
- `tabs`: window tabs, in the title bar.
- `pane_tabs`: pane tabs, a bar at the top of one pane that switches what it shows.
- `panes`: the pane area, a professional app's body of tiled panes with pane tabs.
- `tree`: a folder sidebar that never blocks the UI (`FolderTree`).
- `markdown` (cargo feature): a markdown editor and viewer, with highlighted code and images.
- `highlight` (cargo feature): syntax highlighting.
- `open`: open a file or folder in the desktop's app for it.
- `i18n`: the app's wording in Fluent files, `patina::i18n!()` and `patina::fl!`.
- `ime`: `drop_repeated_preedits`, for `App::raw_input_hook`.

Prefer these to writing your own. When a second app wants a component, it moves into Patina
rather than being copied.

## Make a new app

Start from the templates in `templates/` next to this file. They compile as they are.

1. `cargo init --name <bin>`. Use the **same egui version as Patina** (see Patina's
   `Cargo.toml`; it re-exports `egui`):
   ```toml
   eframe = { version = "0.35", features = ["persistence"] }
   egui = "0.35"
   patina-ui = "0.1"
   ```
   Add `features = ["markdown"]` and so on as the app needs. To build against unreleased
   changes, use `patina-ui = { git = "https://github.com/Sector-F-Labs/patina", branch = "develop" }`
   and read **Unreleased** in Patina's `CHANGELOG.md`.
2. Copy `templates/main.rs` and `templates/app.rs` into `src/`, and replace `APP_NAME`
   (display name), `APP_BIN` (the binary) and `APP_ID` (a reverse-DNS id such as
   `com.example.MyApp`). Copy `templates/i18n.toml` and `templates/i18n/` to the app's root,
   and rename `APP_PKG.ftl` to the package's name with `_` for `-` (`my_app.ftl`): that file is
   the app's wording.
3. Copy `templates/Makefile` to the app's root and replace `APP_BIN`, and `APP_ENV` (the
   env-var prefix, e.g. `MYAPP`) in the screenshot target.
4. Build the app's own panels in `app.rs`'s central panel, in its own modules.
5. Add `README.md`, a `.gitignore` with `target/`, a `LICENSE` and an `AGENTS.md` with the
   commands, layout and gotchas.
6. Run `make check`, then `make` to see the help, then look at the window (below).

The frame needs several calls wired in; [`rules/window.md`](../../rules/window.md) lists them,
and the templates make them.

## Rules for a Patina app

The rules live in Patina's `rules/` folder, one file per part of an app. Before working on a
part, read its file in the Patina clone; `rules/README.md` is the index.

| Working on | Read |
|------------|------|
| the window frame, edges, corners, window buttons | `rules/window.md` |
| the title bar, its menus and buttons | `rules/title-bar.md` |
| tabs | `rules/tabs.md` |
| the status bar, messages | `rules/status-bar.md` |
| buttons, dialog rows, text inputs, pills, drop-downs | `rules/controls.md` |
| menus and context menus | `rules/menus.md` |
| any colour, skins, the Skins menu | `rules/skins.md` |
| any word the app shows | `rules/wording.md` |
| a markdown document | `rules/markdown.md` |
| file or network I/O, opening files, the folder tree | `rules/files-and-threads.md` |
| tests, screenshots, checking how it looks | `rules/testing.md` |

The ones that matter most: menus left and output right in the title bar, nothing clickable under
24 px, every colour from the skin, every word in the Fluent file, and never block the UI. Look at
the app (`rules/testing.md`) before saying it looks right.

## Decisions

Record decisions that are hard to reverse as ADRs in `docs/adr/` (see Patina's
`docs/adr/README.md` and ADR-0002). Number them in order, never rewrite a merged one (write a
new one that supersedes it), and write each when the decision is made.

## Changing Patina

- `make check` (tests and `clippy -D warnings`) must pass.
- A change that alters what apps write adds an **Upgrading** line to **Unreleased** in
  `CHANGELOG.md`, in the same commit.
- Decisions about Patina belong in Patina's ADRs.
- If an app needs something Patina should provide, change Patina rather than working around it.
