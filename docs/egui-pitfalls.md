# egui pitfalls

Traps any egui app can fall into, found in Patina apps. Unlike [known-issues.md](known-issues.md),
each has a known cause and a fix.

## An idle window burning a core

An egui app should sleep when nothing changes. If it uses a whole core while idle, something is
asking for a new frame on every frame, and that frame asks again. Nothing looks wrong on screen.
The only sign is CPU, so check it:

```bash
# CPU ticks (1/100 s) the app used in 5 s while idle; under ~25 is fine, ~500 is a full core.
a=$(awk '{print $14+$15}' /proc/$PID/stat); sleep 5; b=$(awk '{print $14+$15}' /proc/$PID/stat); echo $((b-a))
```

To find what asks, print `ctx.repaint_causes()` at the top of `App::ui`. It names the source line
of every repaint request behind the frame. Print `ui.input(|i| i.raw.events.clone())` too: a
frame with no repaint cause but the same event every time is being woken by the platform.
`WAYLAND_DEBUG=client` shows what the app sends the compositor each frame.

Three causes so far:

### A viewport command every frame

`ctx.send_viewport_cmd` asks for a repaint itself. Sending one unconditionally from `App::ui`,
even one that changes nothing like the same window title, makes every frame ask for the next.
Teleprinter did this with its title. Remember what was sent and send only a change.

### The input method answering egui (Wayland)

While a text field has focus, egui-winit tells the input method where the cursor is after every
frame that had any input (still the case in egui-winit 0.36). On GNOME's Wayland the input method
answers every such update with an empty `Ime(Preedit)` event. That's input, so the next frame
updates the input method again, and so on. It happens with egui's `TextEdit` and with any widget
that sets `PlatformOutput::ime`, as Notebook's editor does.

Fix: call [`ime::drop_repeated_preedits`](../src/ime.rs) from `App::raw_input_hook`. A second
empty preedit in a row changes nothing (the first already ended any composition), so dropping it
ends the loop without breaking typing through an input method.

### Requesting focus every frame (Wayland)

`Memory::request_focus` and `Response::request_focus` also interrupt any input-method
composition. egui-winit does that by disabling and re-enabling text input, which GNOME answers
with an empty preedit, so the next frame runs and requests focus again. The filter above can't
stop this one: the request, not the event, starts it. md-chat kept its message box focused this
way. Request focus only when the widget doesn't have it:

```rust
if !response.has_focus() {
    response.request_focus();
}
```

A focused text field still repaints a few times a second to blink its cursor. That's expected.

## `open_url` with a `file://` URL opens the web browser

`Context::open_url` is for web links. eframe passes the URL to the `webbrowser` crate, which starts
the browser even for `file://`, so a folder opens as a directory listing in Firefox instead of in
the file manager. Photograph, md-chat and Notebook all did this for "Open skins folder". Use
`patina::open::path` for files and folders, which asks the desktop (`xdg-open` on Linux):

```rust
let _ = patina::open::path(&dir);
```

## Items shift when the pointer is on them

egui draws an idle `selectable_label` without its frame, so the border's width goes missing from its
size and comes back when it's hovered. `skin::steady_visuals` evens that out by giving the idle
control the border's width as `expansion`, so the two have to agree: anything that changes
`widgets.*.bg_stroke` afterwards brings the shift back. It has happened in the title bar, the folder
tree, and in menus and drop-downs, where egui's `menu_style` takes the borders off and leaves the
`expansion`. It shows only in skins with borders (Dark Orange, Everforest Dark), not in Default.

Fix: call `skin::steady_controls(ui)` or `skin::steady_visuals(&mut visuals)` after changing the
strokes. `menu::style` does, so use it and `menu::context` in place of egui's `menu_style` and
`response.context_menu`.
