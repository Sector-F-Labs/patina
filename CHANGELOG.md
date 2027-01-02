# Changelog

What changed in each version of `patina-ui`, newest first. **Upgrading** lists what an app has to
change, or should, to take the version; an app that skips it still builds unless it says
otherwise. The other headings say what's new or different. Why each change was made is in the ADR
it names, in [docs/adr](docs/adr/README.md).

Sector F apps build on `develop`, so they get changes before a release: after
`cargo update -p patina-ui`, read **Unreleased** as well. Each change that alters what apps write
is added there in the same commit (ADR-0025).

## Unreleased

### Fixed

- **Small emoji are smooth.** egui has no mipmaps, so the font's 136 px images came out jagged at the
  size of text. `emoji::paint`, and all that draws with it, now shrinks each to the pixels it's drawn
  at. Nothing to change in an app; one that draws `emoji::texture` itself smaller than 136 px should
  use `paint`.

## 0.1.32 — 2027-01-02

### Fixed

- **A modal's darkening stays within the window's rounded corners.** `frame::edges` rounds what
  floats over the whole window, which `egui::Modal` fills as a plain rectangle, so it showed as
  black corners. Nothing to change in an app that calls `edges` last, as it should; one that drew
  its own rounded darkening can go back to `egui::Modal`.

## 0.1.31 — 2026-12-28

### Added

- `frame::windows::size`, for a window opened from another: as big as that one, or the app's usual
  size where that one fills the screen.

### Changed

- **A detachable tab follows the pointer** (ADR-0051): it's drawn under it while dragged, and on
  the Patina desktop it becomes its window as it leaves the old one, held by the pointer until it's
  let go of. `TabStrip::detachable` is called then rather than on the drop.

### Upgrading

- An app with detachable tabs opens the window in the same frame as `detachable` is called, and
  calls `frame::release_grab` in its `raw_input_hook`, as for a window moved by its title bar.

## 0.1.30 — 2026-12-28

### Added

- **Tabs that drag out into windows** (ADR-0050): `TabStrip::detachable` calls the app with a tab
  dropped outside the window, and puts "Move to New Window" in its menu. `patina::frame::windows`,
  with the `windows` feature, opens it: start the app with `windows::run_native` in place of
  eframe's, call `windows::open` with what the tab holds, and offer it only where
  `windows::available()` (Linux and FreeBSD). Nothing to change in an app without them.

## 0.1.29 — 2026-12-26

### Added

- **`skin::add_ons`** lays an app's own TOML files over the skins they name, so an app can colour
  its parts in Patina's built-in skins without a change to Patina (ADR-0049). Nothing to change in
  an app.

## 0.1.28 — 2026-12-24

### Changed

- **Rosé Pine Dawn**'s windows have a darker outline. It was lighter than the shadow beside it, so
  windows looked flat. Nothing to change in an app.

## 0.1.27 — 2026-12-24

### Added

- **`patina::frame::child`**, with the `child-windows` feature: an app's second window (a deferred
  viewport) can say where it opens on Wayland, over its parent or in the middle of the screen, and
  have the main window's shadow. Start the app with `child::run_native` in place of eframe's, then
  call `child::opens` and `child::shadow` in the window's callback (ADR-0048). The middle needs a
  Patina desktop with its ADR-0187. Nothing to change in an app without one.

## 0.1.26 — 2026-12-23

### Changed

- **Everforest Dark** outlines its buttons, drop-downs and other controls, as Dark Orange does: its
  `[controls] border` is a step lighter than their fill. Nothing to change in an app.
- **Rosé Pine Dawn**'s muted text is darker, 5:1 on the background and 4.5:1 on alternate rows, up
  from 3.1:1 and 2.9:1. Nothing to change in an app.

## 0.1.25 — 2026-12-22

### Fixed

- Emoji in a `TabStrip`'s titles are in colour, with the `emoji` feature on and a font installed
  (ADR-0031). They were monochrome shapes or boxes. Nothing to change in an app that does both.

## 0.1.24 — 2026-12-22

### Added

- **A colour picker**, `patina::color`, with a hex field (ADR-0047): `color::picker(ui, &mut
  color)` is a saturation and value square, a hue bar and fields in hex, RGB, HSV or CMYK, and
  `color::button` a swatch that opens it. Use them in place of egui's `color_edit_button_srgba` and
  `color_picker_color32`, and drop any hex field of your own.

### Changed

- A check or radio item in a menu (`Entry::item(..).check(..)`, `.radio(..)`) has the outline a
  checkbox or radio has on a page, idle and under the pointer. egui's menu style took it off.
  Nothing to change in an app.

### Fixed

- Pointing at an item in a drop-down's list, a menu or a submenu no longer shifts it in skins with
  borders, such as Everforest Dark. `menu::style` does it, so an app's own right-click menus should
  open with `patina::menu::context(&response, ...)`, not egui's `response.context_menu(...)`.

## 0.1.23 — 2026-12-21

### Added

- **Pane tabs**, `patina::pane_tabs`: a bar of tabs at the top of one pane of the window, switching
  what that pane shows, as Programmer's open files and terminals (ADR-0045). `PaneTabs::new(titles,
  shown).show(ui)` returns a `PaneTabAction` and each tab's response. The title bar's tabs are now
  called window tabs in the docs; `patina::tabs` is unchanged. `rules/tabs.md` says when to use
  which.
- **The pane area**, `patina::panes`: a professional app's body, tiled into panes with pane tabs,
  split, resized and dragged about by the rule of thirds, from Programmer's (ADR-0046). `Panes<T,
  S>` is the model and `LayoutEntry` keeps it; `PaneArea::begin`, `pane_ui`, `drag_tab`,
  `drag_pane` and `end` draw it. The gallery shows two panes.

## 0.1.22 — 2026-12-21

### Upgrading

- `markdown::Editor::set_image_room` is deprecated and does nothing: an image in markdown is never
  wider than the text, so it doesn't reach into the margins past a short paragraph. Delete the
  call.

### Added

- **Ink**, a built-in high-contrast monochrome skin for e-ink displays: white with black outlines,
  no greys and no colour, a white title bar, square corners and no shadows.
- `monochrome = true` in a skin draws highlighted code in the text colour, keeping its italics
  and underlines (Ink sets it).
- `controls.track` in skins: the slider rail's colour, for skins whose surface is the page colour
  (Ink uses it).
- `controls.text_pressed` in skins: the text on a pressed control, when `text_hover` doesn't read
  on the `pressed` fill (Ink's pressed buttons are black, so their text is white).
- A test that every built-in skin keeps WCAG AA contrast: 4.5:1 for text, links, warnings,
  errors, buttons, the title and text on the accent, and 3:1 for dim text and window buttons.

### Changed

- A shown tab whose panel colour is the same as its bar's is drawn in the selection colours (the
  accent, with the accent's text), so it shows on a skin with a white bar and white panels.
- Text selected in the markdown editor and viewer is drawn in the accent's text colour, as egui's
  own selections are, not in its own colour on the accent, which was unreadable where the accent
  is light (Everforest Dark's green, Catppuccin's mauve). The current search match in a code block
  is drawn in black or white, whichever reads on the accent. Other search matches are a weaker
  tint (20%, was 35%), so the text over them stays readable.
- Built-in skins brought up to that contrast: Dark Orange's link, warning, error and text on the
  accent; Steam Classic's accent, link, warning and error; Rosé Pine Dawn's dim text, link,
  warning and error; and Adwaita's accent, now GNOME blue 4 (`#1C71D8`), as white on libadwaita's
  `#3584E4` is 3.8:1.
- Images in markdown stay within the text's width and line up with it on the left;
  `set_image_room`, which let them reach into the margins centred, no longer does anything.

## 0.1.21 — 2026-12-21

### Added

- `patina::dropdown`: a drop-down a button's height, which lines up in a row of buttons and labels
  as egui's `ComboBox` doesn't under a skin's padding, with its list in the menus' style and never
  wrapping a long name: `Dropdown::new(id, text).width(w).show(ui, ...)`, and
  `dropdown::choose(ui, id, &mut index, &names)` for a choice of names (ADR-0044). Nothing to
  change in an app; one that worked around `ComboBox` sitting low can use this instead. The
  gallery has a Drop-down row.

- `patina::pill`: a large rounded input that keeps no copies of a password (`pill::Field`), the
  round button that sends it (`pill::send`) and buttons as big as it (`pill::button`, in the
  accent or the error colour), from the Sector F Linux greeter and installer, for a login or a
  setup's steps, and for a password dialog at the dialog's width, with `pill::close`, a round
  cross for its corner, in place of Cancel and Authenticate; `pill::Look` for an accent or danger
  button, and `pill::shake` for the shake a refused field gets (ADR-0043).
  Nothing to change in an app. The gallery shows them, with colour
  emoji, other scripts, highlighted code, a context menu, the shortcut hint and the tree's filter
  box and row menu, and has the web view on a tab of its own.

## 0.1.20 — 2026-12-20

### Upgrading

- Nothing has to change to build. To put the app's wording in a Fluent file (ADR-0037): add
  `i18n.toml` beside `Cargo.toml` (`fallback_language = "en-GB"`, and `assets_dir = "i18n"` under
  `[fluent]`), put the messages in `i18n/en-GB/<package>.ftl` (the package's name, `_` for `-`),
  call `patina::i18n!();` at the crate root, and replace each literal with `patina::fl!("id")`.
  The skill's templates do all of this.
- Pass `wgpu_options: patina::frame::wgpu()` in the app's `eframe::NativeOptions` (ADR-0040).
  Without it a window takes wgpu's 64 MiB memory blocks, and on an NVIDIA card without Resizable
  BAR a few windows exhaust the driver's 256 MiB BAR1 and can hang the GPU.
- `TabStrip::noun` and `new_hint` take text the app has translated (`fl!`); the defaults, "Tab"
  and "New Tab (Ctrl+T)", are now in the desktop's language.
- The Calendar and Notebook skins are gone. An app that defaults to either, or a config that names
  it, gets `Default` unless the file is in the app's own skins folder; Rosé Pine Dawn and
  Catppuccin Mocha take their place.
- A web view that fills the bottom of a window with rounded corners paints square over them. Call
  `WebView::round(CornerRadius { sw: radius, se: radius, ..Default::default() })` before `ui`.

### Changed

- `WebView::load` returns whether the page was navigated; `false` before CEF has made the page, so
  an app that loads right after `WebView::new` asks again on a later frame.

### Added

- `FolderTree::hidden(true)` lists files and folders whose names start with a dot, dimmed;
  `.git` stays out (ADR-0042).
- `patina::webview` (feature `webview`): a web page as a widget, Chromium's engine drawn into an
  egui texture with the mouse and keyboard forwarded to it, and links to other sites sent to the
  user's browser (ADR-0041). The gallery has a Web view section. Nothing to change in an app; one
  that uses it calls `webview::init()` first in `main`, ships `libcef.so` and CEF's other files
  beside its binary, and links with `cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN` in its `build.rs`.
- A web view has a right-click menu in Patina's style: Copy (to the desktop's clipboard), Select All,
  Copy Link Address over a link, and Cut and Paste in a text field. CEF's own menu is cleared.
- Ctrl+C and Ctrl+X in a web view put the selection on the desktop's clipboard, not only CEF's own.
- A drag in a web view selects text, and a double or triple click selects a word or a paragraph.
- A `webview::WebView` shows the skin's panel colour until the page has painted, not a hole.
- `open::url`: opens a link in the user's browser.
- Rosé Pine Dawn and Catppuccin Mocha skins, built in, with Everforest Dark's corners (6 px, and
  15 px for the window).
- `TabStrip::busy(&[bool])`: those tabs show a spinner in place of their icon (before the title, in
  any label), as a window list does for an app that's starting. Nothing to change in an app.
- `frame::wgpu`: eframe's wgpu settings with the device asking for small memory blocks
  (ADR-0040).
- An Adwaita skin, built in: libadwaita's colours, light or dark as the desktop's style is
  (ADR-0039).
- A skin's `[dark]` section, with `colors`, `controls` and `window`, gives it a dark face: such a
  skin follows the desktop's light or dark style, and `Skin::follows_desktop` is true for it.
- `FolderTree::show_with_menu`: `show`, with a closure drawing each row's right-click menu, given
  the row's path and whether it's a folder; the space below the rows gives the root. For an app
  to make or remove files from the tree.
- `FolderTree::relist` lists a folder again while its rows stay shown, and `FolderTree::listed`
  gives the folders listed, for an app to watch and show files another program creates or removes.
- `markdown::Editor::set_fit`: the editor takes only the height its document needs, with no space
  below to click into no empty paragraph after closing code, and no Copy on code blocks, for a popup showing a little markdown (Programmer's hovers).
- `fallback` (feature `fallback`): characters the app's fonts lack are found among the
  system's fonts and added after the app's own (ADR-0038). Call `fallback::cover(ctx, text)` with
  text as it's loaded or changes; a cache of laid-out text checks `fallback::generation(ctx)`.
- `dialog::shortcut_hint`: the shortcut that reaches an input, greyed at its right while it's
  empty. `FolderTree::set_filter_shortcut` shows one in the filter box, `focus_filter` gives the
  box the keyboard, and `filter_focused` says whether it has it.
- `FolderTree::opened` and `FolderTree::open_folders`: the folders open in a tree, for an app to
  keep between runs and open again.
- `highlight`: a Containerfile syntax of its own, in place of bat's Dockerfile: images, stages,
  flags, variables, `KEY=value`, ports, exec-form arrays, heredocs, and RUN, CMD and ENTRYPOINT
  as shell. `detect` finds it by name (`Containerfile`, `Dockerfile.dev`, `app.containerfile`)
  whatever the first line, and `language_for("dockerfile")` gives it.
- `TabStrip::groups`: a line between tabs of different groups, as a window list shows its virtual
  desktops.
- `patina::i18n`: wording in Fluent files (ADR-0037). `patina::i18n!()` embeds the crate's
  `i18n/` folder and picks the language from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`;
  `patina::fl!("id", arg = value)` looks a message up, and fails to compile if the id isn't in
  the English file or its arguments differ. A message a translation lacks is shown in English.
- Swedish (`i18n/sv/`) for Patina's own wording, and `language = "sv"` in
  `~/.config/patina/config.toml` to choose a language over the desktop's (Settings > Language
  writes it): `patina::i18n::LANGUAGES`, `chosen_language` and `config_path`. Apps read it as they
  start. Nothing to change in an app.
- Patina's own wording (the window buttons and window menu, tabs, the folder tree, the markdown
  editor's menus, tables, code blocks and images) is in `i18n/en-GB/patina_ui.ftl`, so it can be
  translated. The English is unchanged.

- `frame::drops::receive(ctx, frame)`: text and files dragged in from other apps on Wayland, which
  winit doesn't take. Call it from `App::ui` next to `shadow::request` (once per window; later calls
  do nothing); `frame::release_grab`, already in `raw_input_hook`, hands them to egui: files as
  `dropped_files`, text as an `Event::Paste` the focused text field inserts. An app that takes drops
  itself (Files, Teleprinter) doesn't call it.
- `[bar] corner_radius` in a skin, and `Skin::bar` (`BarSkin`): the rounding of the desktop bar and
  its menus, so a skin can square them (Steam Classic does). Nothing to change in an app.
- `frame::shadow::request` works on FreeBSD too, where it asked for nothing: the window's shadow was
  gated on Linux, though it's only the Wayland protocol and `memfd_create`, which FreeBSD has. Nothing
  to change in an app.
- The gallery has a Markdown section (`make gallery` builds it with the `markdown` feature): a
  read-only document with a table, links, a list, a quote and code. Nothing to change in an app.
- `emoji::line(painter, text, font, colour, max_width) -> Line`: one line of text for a row drawn
  with a painter, its emoji in colour and the text cut with an ellipsis at `max_width`;
  `Line::size()` and `Line::paint(painter, pos)`. For where `emoji::label` doesn't fit: a name in a
  list, a title in a card. Nothing to change in an app.
- `emoji::label_with(ui, text, size, style)`: `emoji::label` with the text's size and style (strong,
  weak, coloured) chosen. Nothing to change in an app.
- `emoji::hide(&mut job) -> Vec<Placed>` and `emoji::paint_placed(painter, galley, origin, &placed)`:
  colour emoji in a `TextEdit`. Call `hide` on the layout job your layouter makes (emoji take their
  room, invisibly) and `paint_placed` with the edit's `galley` and `galley_pos` after it, as the
  markdown editor does. Nothing to change in an app.
- `tabs::keys_leaving_close(ctx, count, shown)`: `tabs::keys` without Ctrl+W, for an app that uses
  that key for something else (vim's window commands). Nothing to change in an app.

### Added

- `FolderTree::navigate(Nav)` and `set_keyboard(bool)`: the keyboard moves through the tree's rows
  (`Nav::Down`, `Up`, `Top`, `Bottom`, `Open` a folder or go into it, `Close` it or go to its
  parent, `Activate`), done as the rows are drawn; a file to open comes back from `show` as a click
  does. While a filter is on the same calls move through the matches. The row the keyboard is on is
  drawn selected while `set_keyboard(true)`. For an app with vim keys. Nothing to change in an app.

### Changed

- The markdown editor, editing, opens a link in the browser on a plain click, not only on Ctrl-click
  (read-only it still hands the link to the app through `take_link`). To edit a link's text,
  right-click it to put the caret there, or use the arrow keys. In a table, a link in a cell is
  followed the same way and the cell's menu has Edit Cell. A Notebook-like app has nothing to
  change; its users are told that a click opens a link.

### Fixed

- A markdown table's cells showed their inline markdown as source (`[text](url)`, `**bold**`).
  They show as it looks now: links, bold, italic, code and strike-through, until the cell is
  clicked to edit it. A link follows on a click when the editor is read-only (`Editor::take_link`)
  and on Ctrl-click while editing, as in the text. Columns are sized by what shows. Nothing to
  change in an app.
- A menu item with a check or a radio and a shortcut (`Entry::item(..).check(..).shortcut(..)`) showed no
  shortcut in the window's menus: its text was left out. It is a flat button lit when on now, with the
  shortcut at its right. Items without a shortcut keep their checkbox or radio. Nothing to change in an app.
- A `TabStrip` tab showing only its icon was lit, shown or hovered, edge to edge with square corners,
  so at the end of a rounded bar (the Patina desktop's window list) the corners stuck out past it. It
  is lit by a rounded square inside the tab now, as a dock's icons are. Nothing to change in an app.

## 0.1.19 — 2026-11-14

### Fixed

- A window minimised from Patina's own buttons stayed frozen on macOS after it was restored from
  the Dock. egui-winit records `ViewportCommand::Minimized(true)` as `minimized = Some(true)` and,
  on macOS, never reads the state back, so eframe went on treating the restored window as hidden
  and never ran the UI again. The buttons now call `frame::minimise_window(ctx)`, which minimises
  the `NSWindow` directly on macOS and sends the viewport command elsewhere.

### Upgrading

- If the app sends `ViewportCommand::Minimized(true)` itself (a menu item, a shortcut), call
  `patina::frame::minimise_window(&ctx)` instead, from the UI thread. On macOS the viewport
  command leaves the window frozen after a restore.

## 0.1.18 — 2026-11-13

### Added

- `Menus::app_name("Photograph")`: the app's name as macOS's menu bar shows it, and the title of
  the app menu. A packaged app gets its name from `Info.plist` (`CFBundleName`); a binary run on its
  own (`cargo run`) showed its file name in lower case. Sets the process name; nothing happens
  off macOS. Optional.

## 0.1.17 — 2026-11-13

### Changed

- A maximised window keeps its rounded corners, border and the window shadow's shape, as on macOS
  and Windows. Squaring them as GNOME does is opt-in now: `frame::set_square_when_maximised(ctx, true)`.
  **Upgrading:** an app that wants the old look on Linux calls it once (e.g. in its first frame).

### Added

- `patina::menu::Menus<A>` (ADR-0036, Proposed): an app's menus as data — `Entry::item` with
  `.shortcut`, `.enabled`, `.check`, `.radio` and `.role`, `Entry::separator`, and
  `Entry::submenu` to any depth — and `menus.show(ui) -> Option<A>`, which draws them as egui
  menus in the title bar's left slot and, on macOS, in the screen's menu bar (through `muda`,
  built only there; `menu::set_native(ctx, false)` keeps them in the window). Shortcuts are the
  model's: it handles them on both. Items with a `Role` (About, Settings, Quit) go to the app
  menu on macOS. `ui.menu_button` still works; apps move over one at a time. Nothing to change in
  an app. The gallery's menus use it.
- `TitleBar::window_buttons(WindowButtons)`: `WindowButtons::MacOs` draws red, yellow and green
  traffic lights at the left, `Patina` the existing buttons at the right. The default is
  `WindowButtons::platform()`: macOS's on macOS, Patina's elsewhere. Nothing to change in an app.

## 0.1.16 — 2026-11-13

### Fixed

- Hovering a button, selectable label or other control no longer moves it by its border's width:
  `Skin::visuals` and `Skin::apply` now apply `skin::steady_visuals` (what `steady_controls` did
  for the tree and the title bar) to every control. Nothing to change in an app.

### Added

- `patina::emoji` (cargo feature `emoji`): colour emoji from a bundled Noto Color Emoji (SIL OFL),
  painted as images because egui draws no colour glyphs. `emoji::label(ui, text)` shows text with
  its emoji in colour; `emoji::runs` splits text into plain and emoji runs, and `glyph`, `texture` and
  `paint` are the pieces, for a widget that lays text out itself. It is Teleprinter's code (its
  ADR-0013), shared. The font is not in `patina-ui`, because at 10 MB it takes the package over
  crates.io's size limit: apps give it one with `emoji::install` or `install_file`
  (Sector F's apps use the `patina-emoji-font` git crate in this repository; see Upgrading). The feature adds about 11 MB to the binary (ADR-0031).
- `patina::dialog`: a row of buttons the size of the title bar's (ADR-0032). `dialog::buttons(ui)`
  gives the buttons in a `ui` 10 by 5 px of padding, at least 24 px high, 8 px apart, as the bar's
  (ADR-0028); `dialog::primary(ui, text)` is the button Enter presses, in the skin's accent.
  The constants are `BUTTON_PADDING`, `BUTTON_HEIGHT` and `BUTTON_GAP`. The title bar's buttons are
  unchanged.
- `dialog::text_edit(ui, &mut text)`: a single-line input padded as a button is (10 by 5 px) and
  at least 24 px high, since egui's `TextEdit` takes its 4 by 2 px margin from no style (ADR-0034).
  The size is `dialog::input_size(ctx)`, which a skin sets with `[controls] input_padding` and
  `input_height` (`Skin::apply` does it), and an app with `dialog::set_input_size`. `INPUT_PADDING`,
  `INPUT_HEIGHT` and `InputSize` are the pieces. The folder tree's filter box uses it, so it is 24
  px high now, up from 22, and the text starts 10 px in, up from 4.
- The markdown `Editor` draws emoji in colour when both `markdown` and `emoji` are enabled: they
  are laid out invisibly, so cursor, selection and wrapping work as before, and the colour image is
  painted over them.

### Changed

- Every button is a title bar button's size by default (ADR-0035): `Skin::apply` sets egui's
  `spacing.button_padding` to 10 by 5 px, or to the skin's `[controls] button_padding` (`[4, 1]` is
  egui's old size), so plain buttons, drop-downs, drag values and selectable labels are about 24 px
  high, as dialog buttons and inputs are, with no change in the app. `Skin::spacing()` is the
  value. Tabs, menus and the title bar, which size themselves, don't change. The folder tree's rows are
  `tree::ROW` (24 px) apart whatever the buttons' size, as a list's are.
- Markdown tables look and lay out like HTML's (ADR-0033): joined cells with borders, text that
  wraps, as wide as the content wants up to the text's width, and images in cells (`![alt](src)`,
  `<img>`, inside a link too) shown. `markdown::embeds::table` takes the document's folder before
  the id; the `Editor` does this itself.

### Upgrading

- **Buttons are bigger by default: look at toolbars and dense panels.** Plain egui buttons are
  about 24 px high now, not 18, and 12 px wider; a row of them takes more room. To keep a place as
  it was, set `ui.spacing_mut().button_padding = egui::vec2(4.0, 1.0)` in a scope there, or have
  the skin say `[controls] button_padding = [4, 1]`. `dialog::buttons` is still how a row gets
  the 8 px gap and the least height. **An app's own list or tree made of `selectable_label`s grows with
  the buttons**: set its own `button_padding` in the list's scope, as `tree::Tree` does.

- **Apps with dialogs, or any row of buttons outside the title bar: call `patina::dialog::buttons(ui)`
  first inside the row's layout, and make the button Enter presses `patina::dialog::primary`.**
  egui's buttons are 18 px high and look small next to the bar's. Right-align the row, the primary
  button rightmost (`Layout::right_to_left`, adding it first). An app with its own copy of the
  bar's button spacing can delete it. Nothing changes until you call it.
- **Apps that show text with emoji in it: enable the `emoji` feature, install a font and show that
  text with `patina::emoji::label`.** The font isn't in `patina-ui` (10 MB is over crates.io's size
  limit) and Patina doesn't look for one: once at start-up, give it the bytes of a Noto Color
  Emoji in its CBDT build (PNG images), or a path:

  ```rust
  patina::emoji::install(font_bytes);   // &'static [u8]
  patina::emoji::install_file(&path);   // a file you ship or the user picks
  ```

  Each says `false` if the font isn't usable; emoji then stay as egui draws them. Sector F's apps
  use our copy, a git dependency (crates.io refuses those, so not for a published app):

  ```toml
  patina-emoji-font = { git = "https://github.com/Sector-F-Labs/patina", branch = "develop" }
  ```

  and `patina::emoji::install(patina_emoji_font::FONT);`. egui's own labels still draw emoji as
  monochrome shapes. Nothing else changes.

## 0.1.15 — 2026-11-06

### Added

- `frame::shadow::request(&frame)` asks the compositor to draw a drop shadow around the window,
  through KDE's `org_kde_kwin_shadow` protocol (the Patina compositor and KWin draw it; others
  show nothing). `request_styled` takes a `shadow::Style` (ADR-0030).
- `shadow::Style` also has `spread`, `offset_x` and `color` (a grown or shrunk shape, a sideways move and
  a tint), with defaults that look as before; build one with `..Style::default()`.
- `frame::shadow::tiles(style)` is public: the eight tiles and offsets a client with Wayland objects of
  its own attaches to a surface (patina-shell does, for the HUD's layer surfaces).

### Upgrading

- **Apps that draw their own frame: call `patina::frame::shadow::request(frame)` from
  `App::ui`,** with eframe's `Frame`, when the frame is the app's own (ADR-0030). Without it the
  window has no shadow; nothing else changes.

### Fixed

- A local image in the markdown editor shows its file again when another program changes it (checked
  twice a second while shown), instead of staying as first loaded until the app restarts.

## 0.1.14 — 2026-11-04

### Fixed

- Hovering a row of the folder tree no longer shifts it and its neighbours by a pixel with skins
  that stroke their controls, and the borders stay: a control is one size idle, hovered or pressed
  whatever its border. New `skin::steady_controls(ui)` does the same for an app's own lists
  of `selectable_label`s, such as a sidebar.

### Added

- Markdown shows SVG images (with their text), and an `<img src=".." alt="..">` tag alone on its line as an image,
  like `![alt](src)`; the tag is written back as it was until its description is edited.
  `markdown::model::Image` has a new `html` field: an app that builds one sets it to `None`.
- `FolderTree::filter_box(ui)`: a filter box for above the tree; typing replaces the tree with a flat
  list of the names that match, fuzzily (case, spaces and dashes don't matter), each with its folder, looking in folders not yet listed. Ctrl+P and Ctrl+N (or Up and Down)
  move through the matches, Enter opens the one marked (`show` returns it). `set_filter`, `filter`.
  Nothing changes for an app that doesn't call it.
- `markdown::Editor::set_image_room(room)`: images wider than the text may reach `room` points past
  each side of it, centred. Off unless an app calls it.
- `FolderTree::lister(..)`: the tree lists folders from a function you give it instead of this
  machine's disk, for a project on another machine (`tree::Lister`, `tree::Entry`; Programmer's
  ADR-0030). Nothing changes for an app that doesn't call it.

## 0.1.13 — 2026-10-28

### Added

- `FolderTree::files(true)`: the tree lists each folder's files after its subfolders, and `show`
  returns a clicked file as well as a clicked folder (ADR-0029).
- **Everforest Dark**, a built-in skin in the Everforest palette.

## 0.1.12 — 2026-10-25

### Upgrading

- **Source drawn on `code_bg_color` by the app itself: use `extreme_bg_color`,** to match code
  blocks. Only the Default skin looks different; skins set both to `surface` (ADR-0026).
- **Apps with a highlighter of their own: use `patina::highlight`** (feature `highlight`, on with
  `markdown`), so code looks the same everywhere. Apps calling `egui_extras::syntax_highlighting`
  need `egui_extras`' `syntect` feature themselves now; Patina no longer turns it on (ADR-0027).

### Added

- `patina::highlight`, behind the `highlight` feature: Text Editor's highlighter, a line at a time
  and kept between edits, over bat's syntaxes (`Highlighter`, `layout_job`, `detect`,
  `language_for`, `languages`) (ADR-0027).

### Changed

- The title bar's right-hand buttons are sized as Photograph's Render and Edit: 10 by 5 px of
  padding and at least 24 px high, where they were egui's 4 by 1 and 18 high (ADR-0028).
- Code blocks (`markdown::embeds::code`) are filled with `extreme_bg_color`, the text-field
  background, not `code_bg_color`: white or near-black in Default instead of grey (ADR-0026).
- Code blocks and `embeds::code_file` are coloured by `patina::highlight`: bat's languages (TOML,
  TypeScript, Dockerfile...), plain text in the skin's text colour (ADR-0027).
- `make test` and `make check` build every feature.

## 0.1.11 — 2026-10-24

### Upgrading

- **`TitleBar` with `.menu_bar(true)`: add `.span(frame::header_span(ui))`,** called inside the
  header panel, so the menus fill the bar's height. Apps with a `TabStrip` already compute the
  span; pass the same one to both. Without it the menus fill only the 25 px row (ADR-0024).
- **Drop your own Ctrl+T and Ctrl+W.** `tabs::keys` now returns `TabAction::New` for Ctrl+T and
  `TabAction::Close(shown)` for Ctrl+W, and no longer takes Ctrl+Shift+T. A terminal, whose Ctrl+T
  and Ctrl+W belong to the shell, calls `tabs::terminal_keys` instead, which takes them with Shift
  and otherwise matches `keys` (ADR-0020).
- **Context menus: use `patina::menu::context(&response, |ui| ...)`** in place of
  `response.context_menu(...)`, so every menu shares one style Patina can change in one place
  (ADR-0022, ADR-0023).

### Added

- `TitleBar::span(range)` and `frame::header_span(ui)`: the header bar's full height, for its menus
  and tabs (ADR-0024).
- `TitleBar::minimise(false)` leaves the minimise button out, for a desktop with nowhere to
  minimise to.
- `TabStrip::movable(&mut |from, to| ...)`: tabs can be dragged into another order; the app
  reorders its own list (ADR-0021).
- `TabStrip::launchers(&[bool])`: those tabs show only their icon, at half strength, with no
  close button, and are never filled as the shown tab (ADR-0021).
- `tabs::terminal_keys` (ADR-0020).
- `patina::menu`: `style`, egui's menu style, and `context` (ADR-0022, ADR-0023).

### Changed

- The menu bar's menus fill the bar's height, have 10 px either side of their names and no gaps
  between them, and light square in the bar's hover colour. The first menu's name stays where it
  was, and the divider before the tabs stays the row's height (ADR-0024).
- `TabStrip`'s `+` hint says Ctrl+T (ADR-0020).
- Menus are egui's own size. 0.1.11 briefly made menu items 24 px high (ADR-0022); that was
  reversed before the release (ADR-0023). The 24×24 minimum stays for other clickable elements.

### Fixed

- A short panel at a window corner, such as the status bar, keeps the window's full corner radius,
  so its background no longer shows outside the border's curve.

## 0.1.10 — 2026-10-19

### Upgrading

- **Markdown: enable the `markdown` feature** to use `patina::markdown`, and call
  `patina::markdown::install(ctx)` once at start-up for its fonts and image loaders
  (ADR-0015).
- **Touchpad scrolling: call `patina::kinetic::glide(ctx, raw_input)` from
  `App::raw_input_hook`,** before anything else reads the scroll events, so a flick keeps
  scrolling after the fingers lift (ADR-0019).
- **Every app has a status bar** along the bottom: the version, then the latest message coloured
  by level, then the app's own status. Menus don't report; their results go to the bar. Apps build
  it themselves for now (ADR-0016).
- **The skin menu lists every skin, then Follow desktop / Light / Dark, then Reload skins, Copy
  built-in skins to folder and Open skins folder,** the same in every app, with no messages in it
  (ADR-0017).

### Added

- `patina::markdown`, behind the `markdown` feature: Notebook's markdown `Editor`, with a
  read-only mode, find (`set_search`, `find`) and the model, embeds and fonts it's built on.
  `embeds::code_file` and `embeds::mark` show a file's code with marked lines (ADR-0015).
- `patina::kinetic::glide` (ADR-0019).
- `TabStrip::icons` and `TabStrip::label(TabLabel)`: tabs with icons, titles or both (ADR-0018).
- `TabStrip::tab_menu`: an app's own items in each tab's menu, before Close.
- `TabStrip::own_menu`: the app opens a tab's menu itself, where it has no room for one.
- `TabStrip::own_tooltip`: the app shows a hovered tab's title itself.
- `TabStrip::separator(false)`: tabs that stand alone, without the line before them.

### Changed

- `TabStrip::show` takes `mut self`; callers are unchanged.

### Fixed

- A tab's icon is drawn on whole pixels, so it isn't blurred.

## 0.1.9 — 2026-10-16

### Added

- `TabStrip::closable(false)`: tabs that can't be closed (ADR-0014).

## 0.1.8 — 2026-10-15

### Added

- `TabStrip::new_tab(false)` leaves out the `+` tab and the menu's New item, and
  `TabStrip::noun("Window")` makes the menu and close button say Close Window (ADR-0012).
- `tabs::keys`: Alt+1 to Alt+9 show that tab (ADR-0013).

## 0.1.7 — 2026-10-14

### Upgrading

- **Load skins from `skin::app_dir("<app>")`,** `~/.config/<app>/skins`, named after the app's
  config folder, and point the skin menu's Copy and Open at it. `skin::shared_dir` is deprecated
  and apps no longer read `~/.config/patina/skins/`; skins there have to be moved (ADR-0011).

### Added

- `skin::app_dir` (ADR-0011).

## 0.1.6 — 2026-10-13

### Added

- `patina::open::path(path)`: opens a file or folder with the desktop's opener, not the browser
  (ADR-0010).

## 0.1.5 — 2026-10-13

### Added

- `patina::tabs`: `TabStrip`, tabs in the title bar moved from Teleprinter, with `span`,
  `id_salt`, `new_hint` and `tab_id`; `TabAction` (`New`, `Show`, `Close`); and `tabs::keys`
  for Ctrl+PageUp/PageDown and Ctrl+Shift+T (ADR-0009).

## 0.1.4 — 2026-10-13

### Added

- `frame::can_minimise_and_maximise()`, for apps that offer minimise or maximise elsewhere
  (ADR-0008).

### Changed

- Where the compositor can't minimise or maximise (dwl for now), the header bar shows only close,
  and the window menu and double-click leave them out (ADR-0008).
- Adds `libc` as a Linux-only dependency.

## 0.1.3 — 2026-10-12

### Upgrading

- **Apps with text fields: call `patina::ime::drop_repeated_preedits(ctx, raw_input)` from
  `App::raw_input_hook`.** Without it, on GNOME's Wayland, a focused text field keeps an idle
  window repainting at a full core. See [docs/egui-pitfalls.md](docs/egui-pitfalls.md).

### Added

- `patina::ime::drop_repeated_preedits`.
- [docs/egui-pitfalls.md](docs/egui-pitfalls.md): finding what keeps an egui app repainting.

## 0.1.2 — 2026-10-11

### Added

- Built-in Calendar, Notebook and Steam Classic skins in `skin::BUILT_IN` (ADR-0005).

### Changed

- `TitleBar` recolours its controls when the skin's title bar differs from the panel, and paints
  the title in the skin's `title_text`. Apps that did this themselves (Calendar, Notebook) can
  drop it (ADR-0005).

## 0.1.1 — 2026-10-11

### Fixed

- Title bar controls no longer shift when one is hovered under a skin that strokes controls
  (Dark Orange).

## 0.1.0 — 2026-10-11

The first release: the frame, folder tree and design language of Photograph and UnAmp.

- `patina::frame`: the app's own window frame, with `TitleBar`, `FrameStyle`, GNOME-style window
  controls, resize edges and rounded corners (ADR-0003).
- `patina::appearance`: follows the desktop's light/dark setting.
- `patina::skin`: skins in the suite format, with app sections and Dark Orange built in
  (ADR-0004).
- `patina::tree`: a sidebar folder tree that lists folders on worker threads.
- Re-exports `egui` 0.35; apps use the same version.
