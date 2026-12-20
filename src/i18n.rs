//! Wording and translations (ADR-0037): the words an app shows live in Fluent files beside its
//! code, not in string literals inside it, so they can be changed and translated without
//! touching Rust.
//!
//! An app keeps its wording in `i18n/en-GB/<package>.ftl`, the package's name with `_` for `-`
//! (`text_editor.ftl`); British English is the source and the fallback for every other language.
//! Beside its `Cargo.toml` goes an `i18n.toml`:
//!
//! ```toml
//! fallback_language = "en-GB"
//!
//! [fluent]
//! assets_dir = "i18n"
//! ```
//!
//! `patina::i18n!()` at the crate root embeds the files and picks the language: the one chosen in
//! Settings (`language` in `~/.config/patina/config.toml`), else the desktop's locale
//! (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`). It's read when an app starts. And `patina::fl!` looks a message up:
//!
//! ```ignore
//! patina::i18n!();
//!
//! ui.button(patina::fl!("new-folder"));
//! ui.label(patina::fl!("items-selected", count = n));
//! ```
//!
//! `fl!` checks at compile time that the message is in the English file and that the
//! arguments are the ones it uses, so a typo or a removed message doesn't build. A translation is
//! another folder beside `en-GB` (`i18n/sv/files.ftl`); a message it lacks is shown in
//! English.

use std::sync::LazyLock;

use i18n_embed::fluent::FluentLanguageLoader;

#[doc(hidden)]
pub use i18n_embed::fluent::FluentLanguageLoader as Loader;
#[doc(hidden)]
pub use i18n_embed_fl::fl as fl_impl;
#[doc(hidden)]
pub use rust_embed::{self, RustEmbed};

/// The language the wording is written in, and what's shown when a translation lacks a message.
const SOURCE: &str = "en-GB";

/// The languages Patina and the apps are translated into, each with its name in itself: what
/// Settings offers. A folder `i18n/<code>/` in each app is a translation.
pub const LANGUAGES: [(&str, &str); 2] = [("en-GB", "English (UK)"), ("sv", "Svenska")];

/// Where the language chosen in Settings is kept: `language = "sv"` in
/// `~/.config/patina/config.toml`, beside the skin.
pub fn config_path() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|d| d.join("patina").join("config.toml"))
}

/// The language chosen in Settings, if one was: it comes before the desktop's own (`LANGUAGE`,
/// `LC_ALL`, `LANG`), which is what applies when none was chosen.
pub fn chosen_language() -> Option<String> {
    let text = std::fs::read_to_string(config_path()?).ok()?;
    let table: toml::Table = text.parse().ok()?;
    let code = table.get("language")?.as_str()?.trim();
    (!code.is_empty()).then(|| code.to_string())
}

/// A loader for the package `package`, with the language chosen in Settings, else the ones the
/// desktop asks for, that `assets` has, and English under them. Its file is the package's name with `_` for `-`, as `fl!`
/// looks for it.
#[doc(hidden)]
pub fn loader(package: &str, assets: &dyn i18n_embed::I18nAssets) -> FluentLanguageLoader {
    let domain = package.replace('-', "_");
    let domain = domain.as_str();
    let loader = FluentLanguageLoader::new(domain, SOURCE.parse().expect("en-GB is a language"));
    let mut requested = i18n_embed::DesktopLanguageRequester::requested_languages();
    if let Some(chosen) = chosen_language().and_then(|c| c.parse().ok()) {
        requested.insert(0, chosen);
    }
    if let Err(e) = i18n_embed::select(&loader, assets, &requested) {
        eprintln!("{domain}: the wording couldn't be loaded: {e}");
    }
    // Fluent wraps each argument in Unicode isolation marks for right-to-left text; egui draws
    // them as boxes.
    loader.set_use_isolating(false);
    loader
}

/// Embeds the crate's `i18n/` folder and makes the loader `fl!` reads, `crate::i18n::LOADER`.
/// Call it once, at the crate root.
#[macro_export]
macro_rules! i18n {
    () => {
        #[doc(hidden)]
        pub(crate) mod i18n {
            #[derive($crate::i18n::RustEmbed)]
            #[folder = "i18n/"]
            #[crate_path = "patina::i18n::rust_embed"]
            struct Wording;

            /// The app's wording in the desktop's language (`patina::i18n`).
            pub(crate) static LOADER: ::std::sync::LazyLock<$crate::i18n::Loader> =
                ::std::sync::LazyLock::new(|| {
                    $crate::i18n::loader(env!("CARGO_PKG_NAME"), &Wording)
                });
        }
    };
}

/// A message from the crate's wording: `fl!("id")`, or with arguments,
/// `fl!("id", name = value)`. Checked against the English file when it's compiled.
#[macro_export]
// `crate` is the calling crate's on purpose: each crate has its own wording and loader.
#[allow(clippy::crate_in_macro_def)]
macro_rules! fl {
    ($($args:tt)*) => {
        $crate::i18n::fl_impl!(crate::i18n::LOADER, $($args)*)
    };
}

#[derive(RustEmbed)]
#[folder = "i18n/"]
#[crate_path = "rust_embed"]
struct Wording;

/// Patina's own wording: the window buttons, tabs, the tree and the markdown editor.
pub(crate) static LOADER: LazyLock<FluentLanguageLoader> =
    LazyLock::new(|| loader(env!("CARGO_PKG_NAME"), &Wording));

#[cfg(test)]
mod tests {
    #[test]
    fn messages_come_from_the_file_without_isolation_marks() {
        assert_eq!(crate::fl!("window-close"), "Close");
        assert_eq!(crate::fl!("tab-new", noun = "Window"), "New Window");
    }

    #[test]
    fn swedish_has_every_message_english_has() {
        let ids = |text: &str| -> Vec<String> {
            text.lines()
                .filter_map(|l| l.split_once(" = "))
                .map(|(id, _)| id.to_string())
                .filter(|id| !id.starts_with(['#', ' ']))
                .collect()
        };
        let english = ids(include_str!("../i18n/en-GB/patina_ui.ftl"));
        let swedish = ids(include_str!("../i18n/sv/patina_ui.ftl"));
        assert_eq!(english, swedish);
    }

    #[test]
    fn swedish_is_picked_when_asked_for() {
        let loader = super::FluentLanguageLoader::new("patina_ui", "en-GB".parse().unwrap());
        i18n_embed::select(&loader, &super::Wording, &["sv".parse().unwrap()]).unwrap();
        assert_eq!(loader.get("window-close"), "Stäng");
    }
}
