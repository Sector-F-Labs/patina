# 0050. A tab dragged out is a window of its own, in one process

Date: 2026-12-28

## Status

Accepted; on the Patina desktop the window opens in the pointer's hold since
[0051](0051-a-tab-leaving-its-window-is-a-window-in-the-pointers-hold.md). The user asked for tabs in Teleprinter, Text Editor and the like to become windows when
dragged out, as VS Code's do, and that it be Patina's.

## Context

`TabStrip` could reorder tabs ([0021](0021-tabs-that-move-and-launchers.md)) but not let one leave.
What's in a tab is live: a running shell, text not saved, undo steps. It has to move, not be opened
again.

- **Another process** would need a shell's pty and the terminal's whole state sent to it, and each
  app would need a way of its own to do that.
- **egui's viewports** are one process, but hang off a root window: eframe ends the app when that
  one closes, and on Wayland a window can't be hidden to keep it alive. Any window may be closed
  first here.
- **Several eframe apps on one event loop** have no root among them. `eframe::create_native` makes
  an app to be run by a loop of ours, which `frame::child` already relies on
  ([0048](0048-an-app-s-second-window-says-where-it-opens-and-asks-for-its-shadow.md)).

## Decision

- **`TabStrip::detachable`** calls the app with a tab dropped more than 16 px outside the window,
  or whose menu's "Move to New Window" was chosen, which is the way for a maximised window. A
  window's only tab can't be detached. It's a callback, as `movable` is, not a `TabAction`: a new
  variant would break every app that matches them.
- **`frame::windows`**, behind the `windows` feature: `run_native` in place of eframe's, `open` for
  another window, `quit` for them all. Each window is an eframe app with its own `egui::Context`,
  on one thread, so an app hands over a tab by value.
- **The event loop is stopped and run again** to open a window, as making one needs the loop
  itself, and when one of several closes, as eframe has then asked the loop to exit. The app keeps
  its windows across that.

## Consequences

- An app says what it hands over; textures and laid-out text belong to a window and are made again.
- What was one per process is now one per window or shared, by the app's choice: a socket, a
  session file, settings.
- A window that crashes takes the others with it.
- Linux and FreeBSD only: winit says windows may not outlive a run of the loop, which its Wayland
  and X11 code allows and macOS's may not. `windows::available` says so, and elsewhere tabs just
  don't detach.
- `frame::child` has a `run_native` of its own; an app can't use both yet.
- On Wayland the compositor places the new window, not the drop. A tab can't be dropped into
  another window.

## Revisit when

- eframe can keep an app without a root window, or winit's loop makes windows from inside it.
- Wayland's `xdg_toplevel_drag` is in winit and the Patina desktop: it's how a browser's tab follows
  the pointer out and into another window.
