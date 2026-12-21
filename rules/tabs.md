# Tabs

Implemented by `patina::tabs`.

- **Tabs go in the title bar,** as `TabStrip` at the end of its left slot, with `.span(range)`
  for the bar's full height. The title bar's own title is left empty
  ([ADR-0009](../docs/adr/0009-tabs-in-the-title-bar.md)).
- **The app owns its tabs.** The strip takes their titles and the shown index and returns an
  `Option<TabAction>` (`New`, `Show(i)`, `Close(i)`), which the app applies. Patina keeps no tab
  state. What closing the last tab does is the app's call (Teleprinter closes the window).
- **Keys, from `tabs::keys(ctx, count, shown)`,** called before the app's widgets, since it
  consumes them: Ctrl+T new, Ctrl+W close the shown tab, Ctrl+PageUp/PageDown wrapping round,
  and Alt+1 to Alt+9 for the nth tab when it exists (Alt+9 is the ninth, not the last)
  ([ADR-0013](../docs/adr/0013-alt-and-a-number-shows-that-tab.md),
  [ADR-0020](../docs/adr/0020-ctrl-t-and-w-and-a-terminals-keys.md)).
- **A terminal uses `tabs::terminal_keys`**: Ctrl+Shift+T and Ctrl+Shift+W, since Ctrl+T and
  Ctrl+W are the shell's, and sets its own `new_hint`.
- **Options, each off by default:**
  - `.new_tab(false)` leaves out the `+` tab and the menu's New; `.noun("Window")` names a tab in
    the menu and tooltips ([ADR-0012](../docs/adr/0012-tab-strip-without-new-tabs.md)).
  - `.closable(false)`: no cross, no middle-click close, no Close in the menu
    ([ADR-0014](../docs/adr/0014-tabs-that-cant-close.md)).
  - `.icons(...)` and `.label(TabLabel)`: 18 px icons, a letter in a square until an icon loads;
    icon-only tabs are 44 px wide, titled on hover, with no cross
    ([ADR-0018](../docs/adr/0018-tabs-with-icons.md)).
  - `.movable(...)` lets tabs be dragged into a new order; `.launchers(&[bool])` draws tabs that
    start something as their icon alone at half strength
    ([ADR-0021](../docs/adr/0021-tabs-that-move-and-launchers.md)).
