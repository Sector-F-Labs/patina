# The status bar

([ADR-0016](../docs/adr/0016-a-status-bar-for-messages.md))

- **Every app has one along the bottom,** spanning the window and holding both bottom corners,
  so it's added before any side panel. Its frame is `Frame::side_top_panel` with 10 × 4 px
  margins.
- **Left: the version,** `v0.1.0`, small, in the weak text colour. No app name: the title bar
  has it.
- **Next to it, after a separator: the latest message,** small, red (`error_fg_color`) for
  errors, yellow (`warn_fg_color`) for warnings, the weak text colour otherwise. A message stays
  until the next replaces it. Problems that persist, such as skins that failed to load, stay
  until they're fixed and list their details on hover.
- **Right: the app's own standing information,** such as Photograph's GPU, or nothing.
- **Menus never report.** What an action did, or why it failed, goes to the status bar.
