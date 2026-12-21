# 0045. Pane tabs: a bar of tabs that switch what one pane of the window shows

Date: 2026-12-21

## Status

Proposed. The user asked for a name for the tabs Programmer introduced, which aren't window
tabs, for them to be in Patina and the gallery, and for rules on when to use each. The user
agreed to "pane tabs" and described the split: the title bar's tabs are the projects the app is
for, and the tabs inside switch between things that belong to the one shown. The API is my
design.

## Context

Patina's tabs (ADR-0009) are the window's: a `TabStrip` in the title bar, each tab switching the
whole window. Programmer tiles its editor area into panes (its ADR-0045), and each pane has a bar
of tabs of its own, for the files and terminals it holds. These tabs sit inside the window, one bar
to a pane, and switch only that pane. Programmer drew them with a `tab()` of its own (`src/tab.rs`)
and the bar around them in `App::pane_bar`. "Tab" alone no longer says which is meant.

Names considered: editor tabs (VS Code's word, but a pane here holds terminals too), document
tabs (the same), and inner or sub-tabs (they say where, not what they do). Pane tabs says what
they belong to, and Programmer already calls the tiles panes.

Making them an option of `TabStrip` was ruled out. The two differ in nearly everything: where
they go, their height and width, the shown tab's colour (the panel's, joining the panel below,
against the selection's), the `+` tab, the keys, and the menu. A new variant of `TabAction` was
ruled out as in ADR-0021: apps match it exhaustively.

## Decision

- **Window tabs** are the title bar's `patina::tabs`; **pane tabs** are `patina::pane_tabs`, a
  bar at the top of one pane. Rules and docs use these names.
- A window tab holds one whole thing of the kind the app is for (a project in Programmer) and
  stands in for a window of its own: everything in the window belongs to the shown one. A pane tab
  holds a part of that thing (a file or terminal of the project) and switches one pane. The test:
  if it could have a window of its own, it's a window tab. `rules/tabs.md` states this.
- `PaneTabs::new(titles, shown).show(ui)` draws the bar as Programmer did: the pane's width, 32 px
  tall, scrolling sideways; each tab as wide as its title, the shown one in the selection colour
  with the selection's text, a cross at the end, a middle click closing it, and a line under the
  bar. The app owns the tabs, as with window tabs.
- It returns a `PaneTabsResponse`: a `PaneTabAction` (`Show`, `Close`, `CloseOthers`,
  `CloseRight`, `CloseLeft`; `#[non_exhaustive]`, with `closes(count)` giving the tabs to close),
  each tab's `Response` and the bar's empty part's. With those the app adds hover text, drags a
  tab or the pane, and gives the empty part a menu. Patina doesn't know about panes or splits.
- A tab's menu has the app's items (`.tab_menu`), then Close, Close Others, Close to the Right and
  Close to the Left, in Patina's wording. `.close_hints` gives each cross its hover text.

## Consequences

- Programmer's `src/tab.rs` and most of `pane_bar` go; another app with panes (Teleprinter, if its
  panes get tabs) has the bar ready.
- Dragging tabs between panes, and the rule of thirds, stay in the app: they need the app's tile
  tree. If a second app needs them, the tiles move into Patina and this is revisited.
- There are no pane tab keys yet. Programmer's Ctrl+Shift+W closes the shown file itself.
