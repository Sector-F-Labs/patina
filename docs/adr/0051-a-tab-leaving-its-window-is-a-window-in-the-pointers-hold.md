# 0051. A tab leaving its window is a window in the pointer's hold

Date: 2026-12-28

## Status

Accepted. The user, having tried [0050](0050-a-tab-dragged-out-is-a-window-of-its-own-in-one-process.md):
"I should see the tab being dragged and the window should appear where it got dragged to". Changes
when `TabStrip::detachable` is called there.

## Context

With 0050 nothing followed the pointer, and the window opened where the desktop puts any other. An
app can't do better alone: on Wayland it can't draw outside its windows or place one.

- **`xdg_toplevel_drag`**, the standard's way, attaches a window to a drag and drop. It needs the
  app to start one, with the serial of the press, which winit doesn't give, and Smithay, which the
  Patina desktop is built on, doesn't have it.
- **`xdg_toplevel.move`** from the new window needs a press on that window. The press was on the
  old one.

## Decision

- **`patina-window-v1` version 2 has `set_held`**: a new window opens with a point of it under the
  pointer and moves with it until the button is let go. The compositor already moves windows; this
  starts that with a window that wasn't there when the button went down.
- **Where the desktop has it, `detachable` calls the app as the tab leaves the window**, still
  held, and the window it opens in that frame is in the pointer's hold by the spot on the tab that
  was pressed. Elsewhere it's still called on the drop.
- **The tab is drawn under the pointer while it's inside the window**, everywhere.
- **`windows::size`** gives the new window its size: the old one's, or the app's usual where that
  one fills the screen, as it would be too big to carry.

## Consequences

- There's a moment, about 0.2 s, between the tab leaving and its window showing.
- The old window never hears the button let go, as when it's moved itself. `frame::release_grab`,
  which apps call for that already, stands in for it.
- A tab that has left can't be put back in the same drag, or dropped into another window.
- Only the Patina desktop has the protocol. On others 0050 holds as it was.
