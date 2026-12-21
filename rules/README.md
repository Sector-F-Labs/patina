# Patina's rules

The rules every Patina app follows, one file per part of an app. An agent reads the file for the
part it's working on; a person browses them here to tweak them. Each rule is one bullet: what to
do, in bold, then how, and the ADR that says why. The principles behind them, and why Patina is
built this way, are in [docs/design.md](../docs/design.md).

| File | Read it when working on |
|------|-------------------------|
| [window.md](window.md) | the window frame, its edges and corners, window buttons, setting up the frame |
| [title-bar.md](title-bar.md) | what goes in the title bar, its menus and its buttons |
| [tabs.md](tabs.md) | window tabs in the title bar and their keys, pane tabs at the top of a pane, the pane area |
| [status-bar.md](status-bar.md) | the status bar, and where messages go |
| [controls.md](controls.md) | sizes of anything clickable: buttons, dialog rows, text inputs, pills, drop-downs |
| [menus.md](menus.md) | menus and context menus |
| [skins.md](skins.md) | colours, the skin format, built-in skins, the skin menu |
| [wording.md](wording.md) | any word the app shows |
| [markdown.md](markdown.md) | documents shown or edited with `patina::markdown` |
| [files-and-threads.md](files-and-threads.md) | file and network I/O, opening files, the folder tree |
| [testing.md](testing.md) | tests, screenshots, checking how the app looks |

## Changing a rule

- Change the rule here, where it's stated once. `docs/design.md` and the `patina-app` skill link
  to these files and don't repeat them.
- A rule that is hard to reverse, or that apps already follow, changes with a new ADR in
  `docs/adr/` that supersedes the old one; link it from the rule.
- When a change alters what apps write, add an **Upgrading** line to **Unreleased** in
  `CHANGELOG.md`.
