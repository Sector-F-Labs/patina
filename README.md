# Patina

## Rust desktop apps that feel designed, even if an agent built them

If you ask an agent for an app in one prompt and you get the basic features working, but what follows is a long tail of follow-up prompts to sand down the edges. Even after those, most people can tell it was generated: small print all over the screen that looks like information but tells you nothing, a button for everything, panels nobody asked for, menus with no logic. 

This isn't a problem of inteligence, there are many design decisions to make when building something, and many have tradeoffs that you could justify either way. The outcome is obvious when agents are driven by a stateless API and have context limits.

Patina makes those decisions once by providing a framework in as a mix of agent instructions and prebuild components. 

The design language suggests what should earn space on screen, where actions go, and how menus, shortcuts and windows behave; its Rust APIs on [egui](https://github.com/emilk/egui) carry it out. Every app built on it shares the frame, menus, shortcuts and skins, so people know their way around from one to the next, while layout, colour and character stay each app's own. With those rules and ready-made components in place, the first prompt gets closer to a finished app, and follow-ups go into what makes it worth using instead of fixing what it got wrong.

Guardrails, not a ceiling. egui lets you draw every pixel, so when Patina has no component for something, build it: a node canvas, a photo editor, a 3D scene in the same window as the menus.

![The Patina gallery](docs/gallery-everforest.png)

## Familiar where it matters, different where it counts

Patina apps share useful habits, not a mandatory layout or house style. Menus, window controls, keyboard shortcuts and skin settings behave consistently. Each app chooses its own layout, its own purpose-specific components and its own character. Components are optional; use the ones that help and make the rest yourself.

This is immediate mode's advantage in practice. You can arrange and draw the whole interface from your app's code, combine Patina components with egui widgets, or bring in a custom renderer for a specialized view. Patina's conventions help users feel at home without restricting what the app can become.

[Arcanaeum](https://github.com/divanvisagie/Arcanaeum) shows the kind of range you can achieve with this: its familiar desktop interface includes a custom 3D preview of a Skyrim character and outfit. The same app can put a purpose-built 3D view beside menus, lists and controls, all in one window.

![Arcanaeum's 3D character and outfit preview](docs/apps/arcanaeum-outfit.png)

Below are some example Patina apps with very different jobs:

| [Photograph](https://github.com/divanvisagie/Photograph) | [UnAmp](https://github.com/divanvisagie/UnAmp) | [Gainwire](https://gainwire.divanv.com/) |
| :-- | :-- | :-- |
| ![Photograph](docs/apps/photograph.png) | ![UnAmp](docs/apps/unamp.png) | ![Gainwire](docs/apps/gainwire.png) |
| A photo editor: places, image and adjustments. | A music player with Player, Equalizer, Playlist and Media Library windows. | A guitar amp built by connecting nodes on a canvas. |

They share the frame, desktop light and dark setting, and skins. Their layouts serve their work, guided by Patina's design language and philosophy of [unity in variety](docs/adr/0007-unity-in-variety.md).

## Make generated apps feel designed

Today, building an app often starts with opening an agent and asking it to make something. The agent can implement the features, but without shared design rules it has to invent the frame, menus, shortcuts, labels and control placement for every app. Each choice can seem reasonable on its own; together they produce a generic, cluttered interface, full of details that do not help and with no consistent logic for where anything goes. That is slopware.

This is a hard problem for people too. Interface decisions depend on the app's purpose, and even careful developers make inconsistent choices when every project starts from a blank canvas. A component library can provide widgets; a framework provides the considered decisions about how an app should use them.

Patina gives an agent that design work up front. Its rules say what deserves space, where actions belong, what belongs in menus and which behaviors should stay familiar between apps. The agent can focus on the app's particular job instead of re-deciding those things. It can still make a deliberate exception, add a component Patina does not have or draw a completely custom view.

The framework is documented in plain text and implemented as ordinary Rust APIs:

- [The design language](docs/design.md) explains the ideas behind it.
- [The rules](rules/README.md) say where things go and how they behave, one file per part of an app.
- [ADRs](docs/adr/README.md) record why important decisions were made.
- The [`patina-app` skill](skills/patina-app/SKILL.md) teaches an agent to build an app and includes compiling templates.

Together, they help an agent build an app that feels deeply considered, without constraining what it can do. People can use the same APIs and documentation directly; no agent is required.

## Use Patina

Add the crate:

```toml
[dependencies]
patina-ui = "0.1"
```

Use the frame and title bar in your egui app:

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

The full window setup is in [`src/frame.rs`](src/frame.rs) and [`examples/gallery.rs`](examples/gallery.rs): viewport setup, clear colour, resize edges and input handling. Patina re-exports `egui`; your app must use the same egui version.

## Components

Patina covers the shared desktop pieces and several substantial widgets. The gallery (`make gallery`) shows them together.

| Module | Feature | What it is |
| :-- | :-- | :-- |
| `frame` |  | An app-owned window frame: header bar, minimise, maximise and close, resize edges and rounded corners, with moving and resizing left to the compositor. |
| `tabs` |  | Window tabs, in the title bar, with Ctrl+T, Ctrl+W, Ctrl+PageUp/PageDown and Alt+1–9. Tabs can be closable, movable, launchers, busy or icons; the app handles each `TabAction`. |
| `panes` |  | The pane area: a professional app's body tiled into panes with pane tabs, split, resized and dragged about by the rule of thirds; the layout kept in a config. [ADR-0046](docs/adr/0046-a-pane-area-of-tiled-panes-with-pane-tabs.md) |
| `pane_tabs` |  | Pane tabs: a bar at the top of one pane of the window, switching what it shows, with close items in each tab's menu; the app handles each `PaneTabAction`. [ADR-0045](docs/adr/0045-pane-tabs-switch-what-one-pane-shows.md) |
| `menu` |  | Menus as data (`Menus`, `Entry`): shortcuts, checks, radios and submenus, in the title bar or macOS menu bar. Includes styled context menus. [ADR-0036](docs/adr/0036-menus-are-data-drawn-by-the-platform.md) |
| `skin` |  | A shared skin format with app sections and per-app skin folders. Built-ins include Default, Adwaita, Catppuccin Mocha, Dark Orange, Everforest Dark, Ink, Rosé Pine Dawn and Steam Classic. [Skinning guide](docs/skinning.md) |
| `appearance` |  | Follows the desktop's light or dark setting through the XDG portal. |
| `dialog` |  | Title-bar-sized buttons and text inputs, accent-coloured primary action and shortcut hints. |
| `dropdown` |  | A button-height drop-down that lines up with adjacent controls and uses the menu style. [ADR-0044](docs/adr/0044-a-drop-down-of-patina-s-own.md) |
| `color` |  | A compact colour picker with hex, RGB, HSV and CMYK fields, inline or opened from a swatch. [ADR-0047](docs/adr/0047-a-compact-colour-picker-with-hex.md) |
| `pill` |  | Large rounded inputs and buttons for login, setup and password flows; password input keeps no copies of the password. [ADR-0043](docs/adr/0043-pills-are-a-large-input-and-buttons-for-few-controls.md) |
| `tree` |  | A sidebar folder tree with optional files and dotfiles, filtering and per-row context menus. Folder listing runs on worker threads so slow shares do not freeze the window. |
| `markdown` | `markdown` | In-place or read-only rendered Markdown, with tables, highlighted code and images. [ADR-0015](docs/adr/0015-markdown-from-notebook.md) |
| `highlight` | `highlight` | Syntax highlighting a line at a time, kept between edits to avoid stalling on long files; also provides `layout_job`. [ADR-0027](docs/adr/0027-one-highlighter-for-every-app.md) |
| `webview` | `webview` | A real Chromium page in an egui texture, with forwarded input, selection, clipboard and context menu. It can sit in a Patina tab beside native views. [ADR-0041](docs/adr/0041-a-web-page-is-a-widget-chromium-drawn-into-a-texture.md) |
| `emoji` | `emoji` | Colour emoji rendered from Noto Color Emoji. The app supplies the 10 MB `patina-emoji-font` font from git. [ADR-0031](docs/adr/0031-colour-emoji-from-teleprinter.md) |
| `fallback` | `fallback` | Characters missing from the app's fonts, including runes, Georgian, Amharic and CJK, drawn from system fonts. [ADR-0038](docs/adr/0038-characters-the-app-s-fonts-lack-come-from-the-system-s.md) |
| `i18n` |  | App wording in Fluent files, using the desktop language. `i18n!()` loads messages and `fl!("id")` looks them up at compile time. [ADR-0037](docs/adr/0037-wording-lives-in-fluent-files.md) |
| `kinetic` |  | Touchpad flicks continue scrolling after fingers lift. [ADR-0019](docs/adr/0019-kinetic-scrolling-on-a-touchpad.md) |
| `ime` |  | Prevents an idle input method from keeping a GNOME Wayland window repainting at full speed. |
| `open` |  | Opens files and folders in their desktop app, and links in the user's browser. |

## Build an app with an agent

The repository includes an agent skill with compiling templates. To build an app, give your agent this prompt:

> Clone https://github.com/Sector-F-Labs/patina, read its README and `skills/patina-app/SKILL.md`, install that skill for me, and then make a new Patina app called *name* that does *what you want*. Run it and look at a screenshot before you tell me it's done.

The agent needs Rust 1.85 or newer, `make` and, on Linux, eframe's system libraries. With no display, it can take screenshots under `xvfb-run`. Copy `skills/patina-app` to your agent's skill directory to keep it available in every project; the agent can do this when asked.

## Develop

```sh
make              # list targets
make gallery      # every component on one screen
make test         # tests
make check        # tests and clippy
make screenshot   # docs/gallery-*.png
```

See [known issues](docs/known-issues.md) for current limitations and [egui pitfalls](docs/egui-pitfalls.md) for traps such as burning a core while idle. Version changes and migration notes are in [CHANGELOG.md](CHANGELOG.md). Decisions are recorded in [docs/adr](docs/adr/README.md); Patina apps should do the same.

## License

BSD-3-Clause
