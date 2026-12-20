# 0037. Wording lives in Fluent files, checked at compile time

Date: 2026-12-09

## Status

Accepted

## Context

Every word Patina and the apps show was a string literal in the Rust: `ui.button("Close")`,
`format!("Close {}", noun)`. Patina and patina-desktop had some 580 of them in the common
widget calls alone. Changing a word meant finding it with grep and rebuilding, someone who doesn't write Rust
couldn't do it, and there was no way to translate an app at all. Patina's own frame said
"Maximise" to everyone.

What was considered:

- **GNU gettext** (`.po`/`.mo` under `/usr/share/locale`) is the standard on Linux and the BSDs:
  GNOME, KDE and the distributions' translation tooling (Launchpad, language packs) are built on
  it. But its key is the English sentence in the code: rewording the English is still a Rust
  edit, and it orphans every translation of that sentence. Its catalogues are installed files,
  where our apps are single binaries that also run from `cargo run` and as folder apps.
- **Project Fluent** (Mozilla's, used by Firefox; `fluent-rs`). Messages have ids, so the English
  is a file like any other language and can be reworded without touching code. It handles
  plurals, gender and arguments in the translation rather than in the code. `i18n-embed` loads it
  and picks the language from the desktop's locale; its `i18n-embed-fl` macro checks message ids
  and arguments against the English file when the code compiles.
- **`egui-i18n`**, an egui-specific crate with a Fluent backend. It has no compile-time check, the
  thing that keeps the code and the file from drifting.
- **Our own lookup on `fluent-bundle`.** Smaller, but we would write the checking macro ourselves.

## Decision

Patina's wording, and each app's, is in Fluent files, read through `patina::i18n`:

- **The source is British English,** `i18n/en-GB/<package>.ftl` (the package's name with `_` for
  `-`), with an `i18n.toml` beside `Cargo.toml` naming `en-GB` as the fallback. A translation is
  another folder (`i18n/sv/`); a message it lacks is shown in English.
- **`patina::i18n!()`** at the app's crate root embeds `i18n/` in the binary (rust-embed, in
  debug builds too, so cargo rebuilds when a file changes) and makes a loader that picks the
  language from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`.
- **`patina::fl!("id", arg = value)`** returns the message. It fails to compile if the id isn't in
  the English file or the arguments differ.
- **Fluent's Unicode isolation marks are off:** egui draws them as boxes.
- **Patina's own components use it too:** the window buttons, tabs, the folder tree and the
  markdown editor read `i18n/en-GB/patina_ui.ftl`. `TabStrip::noun` stays, now passed
  translated by the app; the "Close {noun}" around it is Patina's message.
- **New wording goes in the file, not in a literal.** Names that aren't words (a language's
  name such as Rust, a key such as Ctrl+Q) stay in the code.

## Consequences

- Anyone can change what an app says by editing one text file, and a translator adds a folder;
  neither needs Rust. A typo in an id, or a message removed while code still uses it, doesn't
  build.
- Each app carries `i18n-embed`, `fluent` and `rust-embed`, and `fl!` formats the message on each
  call. egui calls it every frame: one lookup took 55 ns in a release build, so 500 in a frame
  is under 30 µs, and there's no cache. If profiling ever shows them,
  cache in the loader, not in the apps.
- Translations are built into the binary, so adding one means a rebuild and a release. Reading
  extra languages from `/usr/share/<app>/i18n` at run time can be added to the loader later
  without changing the apps.
- `fl!` returns a `String`, so `&'static str` tables of labels become functions or match arms.
- Revisit if the distributions' translation tooling becomes how we get translations (Launchpad,
  for one, is built on gettext), or if an app has to switch language while running (the
  loader can reload; the apps would need to redraw).
