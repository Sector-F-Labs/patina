# Files and threads

- **Never block the UI.** File and network I/O happen off the UI thread. A hung network share can
  slow a view down but never freezes the window.
- **A folder sidebar is `patina::tree::FolderTree`,** which loads lazily off the UI thread
  ([ADR-0029](../docs/adr/0029-the-folder-tree-can-list-files.md),
  [ADR-0042](../docs/adr/0042-a-folder-tree-can-list-dotted-names-dimmed.md)).
- **Open anything on disk with `patina::open::path`,** the desktop's opener; `open_url` is for
  web links ([ADR-0010](../docs/adr/0010-open-files-with-the-desktop.md)).
- Before debugging a window that burns a core, freezes or won't take focus, read
  [docs/egui-pitfalls.md](../docs/egui-pitfalls.md) and
  [docs/known-issues.md](../docs/known-issues.md).
