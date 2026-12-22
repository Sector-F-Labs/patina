# Menus

Implemented by `patina::menu`. The menu bar's place in the title bar is in
[title-bar.md](title-bar.md); the Skins menu is in [skins.md](skins.md).

- **Menus are egui's own size:** 18 px an item, 3 px apart, as Teleprinter's menu bar. Their
  items are the one exception to the 24 px rule
  ([ADR-0023](../docs/adr/0023-menus-are-egui-s-own-size.md)).
- **One style for every menu.** Open a context menu with `patina::menu::context(&response, ...)`,
  and draw any other menu with `patina::menu::style`. egui's own `response.context_menu` and
  `menu_style` make items shift under the pointer in skins with borders.
- **Menus are data.** Build the menu bar as `Menus<A>` of `Menu`s of `Entry`s and draw it with
  `menus.show(ui)`, which returns the clicked item's action; on macOS it's the native menu bar.
  The model owns the shortcuts, so the app doesn't handle them separately. Keep `menu_button` only
  for widgets that aren't items, such as a slider in a popup
  ([ADR-0036](../docs/adr/0036-menus-are-data-drawn-by-the-platform.md)).
- **Editing surfaces get a right-click menu:** Cut, Copy, Paste, Select All.
- **Menus never report.** What an action did goes to the status bar
  ([status-bar.md](status-bar.md)).
