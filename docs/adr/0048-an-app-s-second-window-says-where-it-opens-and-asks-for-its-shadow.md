# 0048. An app's second window says where it opens, and asks for its shadow

Date: 2026-12-24

## Status

Accepted. The user asked for a general way for an app to define this, in place of the Patina
desktop's lists of app ids. It follows
[0030](0030-the-frame-asks-the-compositor-for-the-window-shadow.md).

## Context

UnAmp's Song Info is a window of its own: an egui deferred viewport. It was to open in the middle
of the screen with the main window's shadow, and could do neither on Wayland. No app may place its
windows there, and the shadow is asked for with the window's `wl_surface`, which eframe gives out
for the first window only. The desktop had met this twice (its ADR-0138) and answered with lists of
app ids in the compositor and the tiler, so each such window needed a change to the desktop.

winit makes a window's `WindowId` from its `wl_surface`'s address on Wayland, and an app that runs
eframe's application in its own event loop (`eframe::create_native`) sees every window's id. That
reaches the surface. winit doesn't promise it.

For the place, `xdg-foreign` is the standard way to make one window the child of another knowing
only their surfaces. It can't ask for the middle of the screen. KDE's `org_kde_plasma_surface`
takes coordinates, which an app can't choose well without knowing the free area.

## Decision

- **`patina::frame::child`**, behind the `child-windows` feature: `run_native` in place of
  eframe's, then `child::opens(ctx, class, Opens::OverParent | Opens::Centred)` and
  `child::shadow(ctx, class)` from the window's callback. Off Wayland `run_native` is eframe's.
- **`opens` always makes the window a child** of the one it came from, through `xdg-foreign`.
- **`Centred` is also asked by name** through a protocol of ours,
  `protocols/patina-window-v1.xml`. It names a place and has no coordinates; the desktop decides.
- **An id is used as a surface only once proven:** the first window's id has to equal the address
  in its real handle. If winit changes, child windows go back to having no say and no shadow, and
  nothing is dereferenced.

## Consequences

- An app's window needs no change to the desktop. Other desktops use what they support: KWin the
  shadow, any with `xdg-foreign` the parent.
- Immediate viewports still can't: eframe draws one before any event names its window. Files'
  Quick Look and the Process Manager's windows are these, and stay on the desktop's lists.
- eframe doesn't pass on an error from an application run this way, so `run_native` returns a
  general one if the app was never made, and none if it fails later; the log has eframe's.
- The protocol's XML is copied in the desktop's repository. A change to it is a new version, in both.

## Revisit when

- eframe gives a viewport's handle, or winit's `WindowId` stops being the surface.
- Wayland gains a standard way to ask for the middle of the screen.
