# Tabs

Implemented by `patina::tabs` (window tabs) and `patina::pane_tabs` (pane tabs,
[ADR-0045](../docs/adr/0045-pane-tabs-switch-what-one-pane-shows.md)).

## Which tabs

- **A window tab holds one whole thing of the kind the app is for:** a project in Programmer, a
  shell in Teleprinter, a document in an editor of single documents. It stands in for a window of
  its own: everything in the window (sidebar, panes, status bar) belongs to the shown one, and
  showing another swaps all of it. They go in the title bar.
- **A pane tab holds one part of the thing that's open, in one pane:** a project's files and
  terminals in Programmer. Showing another changes that pane only; the window tab, and the other
  panes, stay. They go in a bar at the top of the pane.
- **The test:** if it could be opened in a window of its own, it's a window tab; if it only means
  something inside what the window has open, it's a pane tab. Pane tabs are never put in the title
  bar, and the parts of a thing are never window tabs.
- **Say which.** In code, docs and wording, write "window tab" or "pane tab" wherever "tab" alone
  could mean either.

## Window tabs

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

## Pane tabs

- **One bar to a pane, at its top,** from `PaneTabs::new(titles, shown).show(ui)`, with
  `.id_salt(pane)` when there are several. Never in the title bar, and never in place of window
  tabs.
- **The app owns its tabs.** `show` returns a `PaneTabsResponse`: an `Option<PaneTabAction>`
  (`Show(i)`, `Close(i)`, `CloseOthers(i)`, `CloseRight(i)`, `CloseLeft(i)`; `closes(count)` lists
  the tabs to close), each tab's `Response` and the bar's empty part's. Hover text, dragging tabs
  or the pane, and a menu on the empty part are the app's, on those responses.
- **A tab's menu** has the app's items first (`.tab_menu`, as Split Right), then Patina's close
  items. `.close_hints` gives each cross its hover text, with the key if there is one.
