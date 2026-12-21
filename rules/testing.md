# Testing and looking at it

- **Test egui code through egui:** build an `egui::Context`, feed `RawInput` events (real pointer
  events for clicks and focus) into `ctx.run_ui`, and assert on the result.
- **Build the app and see it before saying it looks right.**
- **Screenshot mode:** with `<APP>_SCREENSHOT=path.png` set, the app sends
  `ViewportCommand::Screenshot` after about a second, saves the `Event::Screenshot` image with
  the `image` crate, and quits. `<APP>_SKIN` sets that run's skin without saving it.
  `examples/gallery.rs` is the working example. `make screenshot` produces the README's images.
- **No display?** Run under a virtual one:
  `xvfb-run -a -s "-screen 0 1600x1000x24" make screenshot`.
- **Look at the PNG** (read the file back), and change what's wrong.
- **Scratch settings:** run with `XDG_CONFIG_HOME` and `XDG_DATA_HOME` pointed at scratch folders,
  as the Makefile's `SCRATCH_ENV` does, so runs never touch real settings.
