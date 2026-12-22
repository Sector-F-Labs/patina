//! Patina: the shared look and parts of a family of egui desktop apps,
//! Photograph and UnAmp first. Each app can be skinned its own way; Patina
//! is the frame they share and the rules they keep. See `docs/design.md` for
//! the design language and `docs/adr/` for why things are the way they are.
//!
//! - [`frame`]: the app's own window frame, header bar and resize edges.
//! - [`highlight`] (feature `highlight`): syntax highlighting a line at a
//!   time, for editors, code blocks and source files.
//! - [`color`]: a compact colour picker with a hex field, and a swatch button that opens it.
//! - [`appearance`]: following the desktop's light/dark setting.
//! - [`skin`]: skins in the suite format, shared by every app.
//! - [`tabs`]: tabs in the title bar, in place of the window title.
//! - [`tree`]: a lazily loaded sidebar folder tree.
//! - [`ime`]: stops the input method keeping an idle window repainting.
//! - [`menu`]: menus, their items 24 high, and context menus in that style.
//! - [`dialog`]: a row of buttons the size of the title bar's.
//! - [`dropdown`]: a drop-down a button's height, its list in the menus' style.
//! - [`pill`]: a large rounded input, safe for passwords, and buttons its size, for a login or
//!   a setup's steps.
//! - [`i18n`]: the wording in Fluent files, and translations; `i18n!` and `fl!`.
//! - [`kinetic`]: a touchpad flick keeps scrolling after the fingers lift.
//! - [`open`]: opens files and folders in the desktop's apps, not the browser.
//! - [`emoji`] (feature `emoji`): colour emoji, which egui can't draw, as
//!   images from a bundled Noto Color Emoji.
//! - [`fallback`] (feature `fallback`): characters the app's fonts lack,
//!   drawn from the system's fonts.
//! - [`markdown`] (feature `markdown`): markdown shown and edited as Notebook
//!   does, read-only for documentation; source files highlighted.
//! - [`webview`] (feature `webview`): a web page in a window, Chromium's engine drawn into
//!   a texture, with the mouse and keyboard forwarded to it.

pub mod appearance;
pub mod color;
pub mod dialog;
pub mod dropdown;
#[cfg(feature = "emoji")]
pub mod emoji;
#[cfg(feature = "fallback")]
pub mod fallback;
pub mod frame;
#[cfg(feature = "highlight")]
pub mod highlight;
pub mod i18n;
pub mod ime;
pub mod kinetic;
#[cfg(feature = "markdown")]
pub mod markdown;
pub mod menu;
pub mod open;
pub mod pane_tabs;
pub mod panes;
pub mod pill;
pub mod skin;
pub mod tabs;
pub mod tree;
#[cfg(feature = "webview")]
pub mod webview;

/// The egui Patina is built on, so apps use the same version.
pub use egui;
