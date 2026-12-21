# Wording

- **Words go in the Fluent file, not the code.** Every word the app shows is a message in
  `i18n/en-GB/<package>.ftl`, shown with `patina::fl!("id")`; `fl!` won't compile with an id the
  file lacks. A translation is a folder per language
  ([ADR-0037](../docs/adr/0037-wording-lives-in-fluent-files.md)).
- **British English is the source.**
- **Names that aren't words** (Rust, Ctrl+Q) stay in the code.
- **Menus are in words,** not icons ([title-bar.md](title-bar.md)), and in sentence case.
