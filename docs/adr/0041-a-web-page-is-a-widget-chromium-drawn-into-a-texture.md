# 0041. A web page is a widget: Chromium's engine (CEF) drawn into a texture, `patina::webview`

Date: 2026-12-19

## Status

Accepted. The user asked for it: a desktop environment's UI framework should have a web view, as
Windows' and macOS's have, and the desktop's web apps (WhatsApp, Home Assistant) need one.

## Context

The desktop's web apps ran in separate browsers or hosts: Chromium's `--app` mode, and a WebKitGTK
window of our own. Chromium's window has to be framed by the compositor by guessing its app-id and
sends links to whatever browser it likes; WebKitGTK doesn't run sites such as WhatsApp. Neither is
a widget an app can put among its own.

Tried on 2026-12-18 and -19:

- **Tauri** (3.0 alpha, with its CEF runtime): the runtime forces X11 on Linux, so the window runs
  in Xwayland with an empty app-id, and sets no class on it. Tauri adds nothing for one page.
- **CEF in its own windows** (`cef-rs`, Views, `--ozone-platform=wayland`): native Wayland, and a
  window class from `--class`, but the window's app-id depends on the runtime style and was empty
  for one of the two.
- **CEF drawn offscreen**: the page is painted into a buffer and the app owns the window. This
  works, with WhatsApp's login page and a signed-in Home Assistant, and is what this ADR keeps.
- **Servo** (the `servo` crate, 0.1 in 2026): pure Rust and meant for embedding, but too young for
  these sites. It could replace the engine behind the same widget.
- **WebKitGTK** (`wry`, `webkit6`): GTK, not egui, and the engine that doesn't run the sites.

## Decision

- `patina::webview` (feature `webview`) is a widget. `webview::init()` first in `main` runs CEF's
  helper processes (the app's own binary, run again with `--type=`); `WebView::new(ctx, Config)`
  starts CEF with a profile folder and a URL; `WebView::ui(ui)` runs CEF's message loop, uploads
  the newest frame as an egui texture, and forwards the mouse, wheel, keys, text and paste to the
  page while the widget has the pointer or the keyboard. `take_title`, `load` and `closed` let the
  app follow the page.
- CEF is driven from egui's loop: `external_message_pump`, with `on_schedule_message_pump_work`
  waking the context, so an idle page costs no repaints.
- One page per process: CEF is a singleton. A second page is another process.
- A link to another site, clicked or opened in a new window, goes to the user's browser
  (`patina::open::url`, `xdg-open`); the page's own site loads in the view. A redirect, or a
  navigation the page makes itself (single sign-on), stays.
- The app ships `libcef.so` and CEF's resources beside its binary; building the feature fetches
  them. Without the feature nothing of this is built.

## Consequences

- The window, its frame, app-id, title and icon are the app's, Patina's, so the compositor needs
  to know nothing about web apps and links follow the user's browser.
- A signed-in page, an engine that runs the sites that need Chromium, and no browser installed.
- Costs: CEF is over a gigabyte to build in debug and hundreds of megabytes shipped, and a
  security fix in Chromium is a new CEF to ship. Frames are painted in software and copied (one
  copy in CEF, one to the texture), so a busy page costs CPU that GPU texture sharing
  (`OnAcceleratedPaint`) would save.
- Not done: file pickers and downloads, permission prompts (camera, microphone, notifications),
  drag and drop, an input method, the page's clipboard shared with the desktop's, printing,
  and the Chromium sandbox (it needs a setuid helper; CEF runs with `no_sandbox`).
- `cargo test --all-features` and `clippy --all-features` build CEF.

## Revisit when

- Servo runs the sites, or CEF can share a GPU texture with wgpu on Wayland.
- An app needs a second page in one process.
