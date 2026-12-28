# The window

Implemented by `patina::frame`. The title bar's contents are in [title-bar.md](title-bar.md).

- **The app draws its own frame.** The window opens undecorated and transparent, and the top
  panel is a header bar.
- **Offer "System Title Bar"** (`ViewportCommand::Decorations`) as an escape hatch, in case the
  app's own frame misbehaves on someone's desktop.
- **Leave moving, resizing, snapping and tiling to the compositor.** On the bar's empty space:
  drag to move, double-click to maximise or restore, right-click for a window menu.
- **Window buttons:** minimise, maximise/restore and close, 30×22 px, 4 px apart, kept 8 px from
  the right-hand controls.
  - They're quiet until hovered. Close turns red (`#c01c28`, GNOME's, as a default) with a white
    icon on hover.
  - Their colours are skinned apart from the app's buttons.
  - Where the compositor can't minimise or maximise (dwl), only close is shown, and the window
    menu and double-click leave those out too. `frame::can_minimise_and_maximise` decides, for
    now from a table of compositors by process name, because winit 0.30 drops Wayland's
    `wm_capabilities` ([ADR-0008](../docs/adr/0008-window-buttons-follow-the-compositor.md)).
- **Edges:** a one-pixel border in the window stroke colour, and invisible resize handles 5 px
  deep (12 px at the corners), drawn above everything else.
- **Corners:** a 15 px window radius by default (borrowed from GNOME; skins change it), square
  while maximised or full screen.
  - The clear colour is transparent, so the panel holding each corner carries the rounding.
  - A panel too short for its corners, such as a status bar under 31 px, still gets the full
    radius: epaint would round it by at most half its height, so `frame::edges` redraws it.
  - The header bar holds both top corners. The bottom corners belong to whichever panels sit
    there, e.g. a sidebar on the left and the central panel on the right, or a status bar
    across the bottom holding both.
- **The compositor draws the window's shadow,** asked by `frame::shadow::request` on Wayland
  where it has a shadow protocol; elsewhere there's none
  ([ADR-0030](../docs/adr/0030-the-frame-asks-the-compositor-for-the-window-shadow.md)).
- **A second window says where it opens and asks for its own shadow,** with `frame::child`: a
  deferred viewport in an app started through `child::run_native`
  ([ADR-0048](../docs/adr/0048-an-app-s-second-window-says-where-it-opens-and-asks-for-its-shadow.md)).
- **Windows that are equals share a process,** with `frame::windows`: no window is the main one,
  the app runs until the last closes, and closing one never loses unsaved work
  ([ADR-0050](../docs/adr/0050-a-tab-dragged-out-is-a-window-of-its-own-in-one-process.md)).

## Wiring the frame

The `patina-app` templates do all of this but the shadow; keep each when you edit:

- `patina::frame::viewport(builder, custom)` on the `ViewportBuilder`;
- `frame::header_frame` and `TitleBar::new(title, &style).show(ui, left, right)` in the top
  panel, with `.menu_bar(true)` when the left side is `menu_button`s, and
  `.span(frame::header_span(ui))` so the menus fill the bar's height;
- `frame::edges(ctx, radius, border)` after everything else is drawn;
- `frame::clear_color` from `App::clear_color`, so the rounded corners show the desktop;
- `frame::release_grab` from `App::raw_input_hook`, or every second window drag fails;
- `frame::shadow::request(frame)` from `App::ui` when the app draws its own frame, as
  `examples/gallery.rs` does;
- `patina::appearance::watch(&cc.egui_ctx)` once at start-up, and `skin.frame_style(ui.visuals())`
  every frame, because Default follows the desktop.
