# The title bar

Implemented by `patina::frame::TitleBar`. Tabs in the bar are in [tabs.md](tabs.md).

- **Menus left, output right**
  ([ADR-0006](../docs/adr/0006-title-bar-menus-left-output-actions-right.md)). The title sits
  between them, centred on the window, not on the gap between the controls, with an ellipsis
  when there's no room.
- **Left: a standard menu bar, in words:** File, Edit, View, then the app's own menus, then
  Skins. No hamburger menu and no icon toolbar. Actions that make a new item (New Note, New
  Folder) go in the app's sidebar or tree as well as in File.
- **Right: the actions that serve the app's goal,** its main output, next to the window buttons.
  - Photograph: Render, and Edit for the selected photo.
  - Notebook: the Markdown source switch and the formatting buttons.
  - Calendar: Today and the Day/Week/Month switch.

  An app with no output, like UnAmp, a music player, leaves the right side empty.
- **Nothing else goes in the title bar.** Settings, status and secondary information go in the
  menus, a sidebar or the status bar. Photograph's GPU status sits in its status bar.
- **Its buttons are Photograph's:** 10 px either side of the text, 5 px above and below, and at
  least 24 px high ([ADR-0028](../docs/adr/0028-the-bar-s-buttons-are-photograph-s.md)).
  `TitleBar` sizes them.
- **The menu bar's menus fill the bar's height** and sit side by side, 10 px either side of their
  names, lit under the pointer in the bar's hover colour, as a hovered tab
  ([ADR-0024](../docs/adr/0024-the-menu-bar-s-menus-fill-the-bar.md)). Pass the bar's span,
  `frame::header_span(ui)`, to `TitleBar::span`, as to `TabStrip::span`.
- **The bar's padding is 12 px horizontal and 8 px vertical.** The row is 25 px high.
- **On a coloured bar,** the bar's own menus and buttons are drawn in the skin's title colour.
  Their menus open in the skin's normal colours.
