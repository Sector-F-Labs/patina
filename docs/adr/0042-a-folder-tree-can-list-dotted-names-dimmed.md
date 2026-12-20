# 0042. A folder tree can list names starting with a dot, dimmed

Date: 2026-12-20

## Status

Accepted. The user asked for it: Programmer's tree has to show dotfiles, a little grey.

## Context

`FolderTree` always skipped names starting with a dot (ADR-0029). That suits UnAmp and Notebook,
whose folders hold music or notes, but not a project: `.gitignore`, `.github/`, `.cargo/` and
`.env` are files a programmer opens and edits, and Programmer couldn't reach them from its tree.

## Decision

`FolderTree::hidden(true)` lists files and folders whose names start with a dot. They're drawn with
the visuals' weak text colour, in the tree and in the filter's matches, so they read as set apart
from the project's own files. `.git` stays out even then: it's git's store, never edited by hand,
and a filter would otherwise look through its thousands of objects. The option is off by default,
so apps that don't ask see no change.

## Consequences

- Programmer turns it on; the other apps keep their trees as they were.
- A remote project's listing (ADR-0030) follows the same rule, since `arrange` does the skipping.

## Revisit if

- An app wants `.git` listed, or other names left out: then the skipping becomes a list the app
  gives.
