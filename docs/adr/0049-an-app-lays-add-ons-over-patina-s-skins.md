# 0049. An app lays add-ons over Patina's skins

Date: 2026-12-26

## Status

Accepted. The user asked for it, as an overlay: add-ons for each theme, just as TOML files. Adds to
[0004](0004-skins-in-patina.md).

## Context

A skin has the colours of an app's own parts in `[app.<name>]`, and the app reads them with
`Skin::app_section`. In Patina's built-in skins only an app whose section is in Patina's files has
any, as UnAmp's is. An app from anyone else can't add one. It could ship a copy of each skin, which
stops following Patina's, or put its section in the skin's `app` table by hand.

The Patina desktop met this when its bar was to be darker in Everforest Dark. It did it by hand, and
that was more code, and harder to find, than so small a thing should be.

## Decision

- **An add-on is a TOML file in the app**: `skin = "Everforest Dark"`, then `[app.<name>]` sections
  written as in a skin.
- **`skin::add_ons(&mut skins, ADD_ONS)`**, after `load_all`, lays them over the skins they name.
  They're given as `BUILT_IN` is, and `app_section` reads them like any other.
- **An add-on only adds.** A section the skin has is kept whole, so a user's skin has the last word
  and its colours aren't mixed with ones picked to go with others.
- **The shared sections can't be changed**, since a skin should look the same in every app. An
  add-on with one is told so, as is one for a skin that isn't there.

A call that read the section with a fallback, from one file with a table for each skin, was tried
first. It was a second way to read a section, and its file was in a format of its own.

## Consequences

- An app's colours for the built-ins ship with the app, and need no release of Patina.
- They go by the skin's name: a copy under another name doesn't have them.
- `[app.unamp]` stays in Patina's skins until UnAmp moves it.
