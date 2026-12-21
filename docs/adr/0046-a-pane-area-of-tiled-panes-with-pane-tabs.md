# 0046. A pane area: tiled panes with pane tabs, moved about by the rule of thirds

Date: 2026-12-21

## Status

Proposed. The user asked for Programmer's panes to come into Patina as a higher-level
component, for professional apps (Blender, Photoshop and Programmer were named), and for
Teleprinter to keep its own: it's a different use case. The API is my design.

## Context

Programmer's editor area (its ADR-0045) is tiled into panes, each with pane tabs (ADR-0045 here)
of files and terminals. The user splits them, drags a gap to resize, and drags a tab or a pane's
bar onto another pane: on an edge third it goes to that side, on the middle a tab joins the pane's
tabs and a pane swaps places. The tree came from Teleprinter (its ADR-0005, ADR-0008). The model
(`panes.rs`) and the drawing (about 300 lines of `App`) were Programmer's own.

Teleprinter's panes are pinned windows with title bars that fold to them (its ADR-0007), and a
lone terminal has no bar. Making one component serve both was considered and ruled out: one is a
workspace of many things in tabs, the other a set of terminals each its own window, and the
options to cover both would outweigh what they share. Teleprinter keeps its copy of the tree.

A component drawing each pane through a callback was ruled out. An app's pane draws from its
whole state (Programmer's `&mut App`), which holds the panes, so a callback would borrow them
twice.

## Decision

- **`patina::panes`** holds the model, `Panes<T, S>`: the tree, each pane's tabs of the app's
  items `T` (a `Copy` id), the active pane, and state `S` the app keeps per pane (Programmer's
  symbols column). `LayoutEntry<E, S>` keeps it in a config, each item written as the app's `E`
  and `S`'s fields beside the pane's items.
- **`PaneArea`** draws it in three steps with no borrow held between them: `begin` lays the panes
  out over the `Ui` and makes a pressed pane active; the app draws each pane in `pane_ui`, with
  its pane tabs, and calls `drag_tab` or `drag_pane` when one starts to be dragged; `end` draws
  the one-pixel gaps and the active pane's accent border, resizes from the gaps, and shows and
  makes the move by the rule of thirds. It returns which pane a press made active and whether
  something moved.
- The tree loses Teleprinter's folding, which no pane area uses.
- What each pane shows, its tab titles, its menus and what a split opens stay the app's.

## Consequences

- Programmer's `tiles.rs`, `panes.rs` and its drawing go; a new professional app has the body of
  its window ready.
- Teleprinter's tree is now a copy of an older version. A fix to the shared parts is made twice,
  or Teleprinter moves its tree onto `panes::Node` later.
- `T` must be `Send + Sync + 'static` to be kept in egui's memory while dragged.
- There's no folding, no floating or detaching a pane, and no keyboard moves between panes yet.
