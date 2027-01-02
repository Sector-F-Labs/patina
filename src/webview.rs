//! A web page as a widget (feature `webview`, ADR-0041).
//!
//! Chromium's engine, CEF, draws the page offscreen; each frame it paints is uploaded as an
//! egui texture, and the mouse and keyboard egui receives are forwarded to the page. The window
//! is the app's own, so its frame, app-id, title and icon are Patina's, and the app decides
//! what a link does.
//!
//! One page per process: CEF is a singleton. An app calls [`init`] first thing in `main`, and
//! makes a [`WebView`] once its window exists:
//!
//! ```no_run
//! // First thing in `main`: CEF's helper processes run here and exit.
//! patina::webview::init();
//! // ... then, in eframe's creator closure, once the window exists:
//! // WebView::new(&cc.egui_ctx, Config::new("https://example.com", profile_dir))
//! ```
//!
//! The app ships `libcef.so` and CEF's resources beside its binary (building the crate fetches
//! them into `target/`), and links with `-Wl,-rpath,$ORIGIN` (`cargo:rustc-link-arg-bins` in
//! its `build.rs`) so the binary finds them. Links the page follows or opens in a new window to
//! another site go to the user's browser ([`crate::open::url`]); the page's own site stays in
//! the view. Not done: file pickers and downloads, permission prompts, notifications, drag and
//! drop, and the Chromium sandbox, which needs a setuid helper.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use cef::*;

use crate::egui;

/// What a [`WebView`] opens and where it keeps its cookies and logins.
#[derive(Debug, Clone)]
pub struct Config {
    /// The page to open. Its host is "the page's own site".
    pub url: String,
    /// The profile folder: one per app, so logins are the app's own.
    pub profile: PathBuf,
    /// Whether the page takes the keyboard from the first frame. A page that is the whole
    /// window wants it; one among other widgets gets it when clicked.
    pub focus: bool,
}

impl Config {
    pub fn new(url: impl Into<String>, profile: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            profile: profile.into(),
            focus: false,
        }
    }
}

/// Call first in `main`. CEF runs its renderer and GPU processes as this same binary with a
/// `--type=` argument; in one of those this runs it and exits, and in the app itself it returns.
pub fn init() {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = cef::args::Args::new();
    let Some(cmd) = args.as_cmd_line() else {
        return;
    };
    let is_browser = cmd.has_switch(Some(&CefString::from("type"))) != 1;
    let code = execute_process(
        Some(args.as_main_args()),
        None::<&mut App>,
        std::ptr::null_mut(),
    );
    if !is_browser {
        std::process::exit(code.max(0));
    }
}

fn host_of(uri: &str) -> String {
    uri.split("://")
        .nth(1)
        .unwrap_or(uri)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_string()
}

/// What the CEF callbacks, which run on the main thread, share with the widget.
struct Shared {
    /// The view's size in points, and the window's scale. CEF's offscreen views painted at
    /// scale 1 whatever `screen_info` said (a 1100x709 buffer at 1.5 and at 2), so CEF is
    /// given the view in physical pixels at scale 1 and the page is zoomed by the scale:
    /// the buffer is the window's pixels, and the page lays out in points.
    size: (i32, i32),
    scale: f32,
    /// The newest frame, BGRA, until the widget takes it.
    frame: Option<(Vec<u8>, usize, usize)>,
    browser: Option<Browser>,
    title: Option<String>,
    site: String,
    cursor: egui::CursorIcon,
    closed: bool,
    /// What the page said about the spot last right-clicked, for the menu.
    menu: Menu,
    /// The page's selection, as it answered a copy; taken by the widget for the clipboard.
    copied: Option<String>,
}

/// Asks the page for what is selected, in a text field or in the text. CEF has no call for it
/// that answers, so the page says it on the console, where [`Titles`] listens for [`SELECTION`].
const ASK_SELECTION: &str = "(()=>{const e=document.activeElement;const t=e&&typeof e.selectionStart==='number'&&e.selectionStart!==e.selectionEnd?e.value.substring(e.selectionStart,e.selectionEnd):String(getSelection());console.log('\\u0001patina-selection:'+t)})()";
const SELECTION: &str = "\u{1}patina-selection:";

/// What the page's context menu would act on: CEF's own menu is cleared, and the widget draws
/// Patina's with this.
#[derive(Clone, Default)]
struct Menu {
    selection: String,
    link: String,
    editable: bool,
}

thread_local! {
    static SHARED: RefCell<Shared> = const { RefCell::new(Shared {
        size: (1, 1),
        scale: 1.0,
        frame: None,
        browser: None,
        title: None,
        site: String::new(),
        cursor: egui::CursorIcon::Default,
        closed: false,
        menu: Menu { selection: String::new(), link: String::new(), editable: false },
        copied: None,
    }) };
}

/// CEF asks for work from any thread; the egui context is how the main one is woken.
static WAKE: OnceLock<egui::Context> = OnceLock::new();

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    SHARED.with(|s| f(&mut s.borrow_mut()))
}

fn browser() -> Option<Browser> {
    with(|s| s.browser.clone())
}

wrap_render_handler! {
    struct Render;

    impl RenderHandler {
        fn view_rect(&self, _b: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(r) = rect {
                // In physical pixels, at scale 1 (see `Shared::scale`).
                with(|s| {
                    r.width = ((s.size.0 as f32 * s.scale).round() as i32).max(1);
                    r.height = ((s.size.1 as f32 * s.scale).round() as i32).max(1);
                });
            }
        }

        fn screen_info(
            &self,
            _b: Option<&mut Browser>,
            info: Option<&mut ScreenInfo>,
        ) -> ::std::os::raw::c_int {
            match info {
                Some(i) => {
                    let (w, h) = with(|s| {
                        (
                            ((s.size.0 as f32 * s.scale).round() as i32).max(1),
                            ((s.size.1 as f32 * s.scale).round() as i32).max(1),
                        )
                    });
                    let rect = Rect { x: 0, y: 0, width: w, height: h };
                    i.device_scale_factor = 1.0;
                    i.depth = 24;
                    i.depth_per_component = 8;
                    i.rect = rect.clone();
                    i.available_rect = rect;
                    1
                }
                None => 0,
            }
        }

        fn on_paint(
            &self,
            _b: Option<&mut Browser>,
            _t: PaintElementType,
            _dirty: Option<&[Rect]>,
            buffer: *const u8,
            width: ::std::os::raw::c_int,
            height: ::std::os::raw::c_int,
        ) {
            if buffer.is_null() || width <= 0 || height <= 0 {
                return;
            }
            let bytes = unsafe { std::slice::from_raw_parts(buffer, (width * height * 4) as usize) };
            let frame = (bytes.to_vec(), width as usize, height as usize);
            with(|s| s.frame = Some(frame));
            if let Some(ctx) = WAKE.get() {
                ctx.request_repaint();
            }
        }

    }
}

fn cursor_icon(kind: CursorType) -> egui::CursorIcon {
    use egui::CursorIcon as C;
    match kind {
        CursorType::HAND => C::PointingHand,
        CursorType::IBEAM | CursorType::VERTICALTEXT => C::Text,
        CursorType::WAIT => C::Wait,
        CursorType::PROGRESS => C::Progress,
        CursorType::CROSS => C::Crosshair,
        CursorType::MOVE => C::Move,
        CursorType::COLUMNRESIZE | CursorType::EASTWESTRESIZE => C::ResizeHorizontal,
        CursorType::ROWRESIZE | CursorType::NORTHSOUTHRESIZE => C::ResizeVertical,
        CursorType::NOTALLOWED | CursorType::NODROP => C::NotAllowed,
        CursorType::GRAB => C::Grab,
        CursorType::GRABBING => C::Grabbing,
        CursorType::HELP => C::Help,
        CursorType::ZOOMIN => C::ZoomIn,
        CursorType::ZOOMOUT => C::ZoomOut,
        _ => C::Default,
    }
}

wrap_life_span_handler! {
    struct Spans;

    impl LifeSpanHandler {
        /// A page that asks for a window: another site's goes to the user's browser, its own
        /// site opens in this view.
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _disposition: WindowOpenDisposition,
            _gesture: ::std::os::raw::c_int,
            _features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra: Option<&mut Option<DictionaryValue>>,
            _no_js: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let Some(url) = target_url.map(|u| u.to_string()) else { return 1 };
            if host_of(&url) != with(|s| s.site.clone()) {
                let _ = crate::open::url(&url);
            } else if let Some(frame) = browser.and_then(|b| b.main_frame()) {
                frame.load_url(Some(&CefString::from(url.as_str())));
            }
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            with(|s| s.browser = browser.cloned());
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            with(|s| {
                s.browser = None;
                s.closed = true;
            });
        }
    }
}

wrap_request_handler! {
    struct Requests;

    impl RequestHandler {
        /// A click on a link to another site goes to the user's browser. A redirect, or a
        /// navigation the page makes itself (signing in on another domain), stays.
        fn on_before_browse(
            &self,
            _b: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            gesture: ::std::os::raw::c_int,
            redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let (Some(frame), Some(request)) = (frame, request) else { return 0 };
            if gesture == 0 || redirect != 0 || frame.is_main() == 0 {
                return 0;
            }
            let url = CefString::from(&request.url()).to_string();
            if url.starts_with("http") && host_of(&url) != with(|s| s.site.clone()) {
                let _ = crate::open::url(&url);
                return 1;
            }
            0
        }
    }
}

wrap_context_menu_handler! {
    struct Menus;

    impl ContextMenuHandler {
        /// CEF's own menu is empty (offscreen it would be a window of its own); what the page
        /// offers is kept for [`WebView::ui`] to show as Patina's.
        fn on_before_context_menu(
            &self,
            _b: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            if let Some(params) = params {
                let text = |s: CefStringUserfree| CefString::from(&s).to_string();
                with(|s| {
                    s.menu = Menu {
                        selection: text(params.selection_text()),
                        link: text(params.unfiltered_link_url()),
                        editable: params.is_editable() != 0,
                    }
                });
            }
            if let Some(model) = model {
                model.clear();
            }
        }
    }
}

wrap_display_handler! {
    struct Titles;

    impl DisplayHandler {
        fn on_title_change(&self, _b: Option<&mut Browser>, title: Option<&CefString>) {
            with(|s| s.title = title.map(|t| t.to_string()));
        }

        /// The page's answer to [`ASK_SELECTION`]; it isn't shown as a console message.
        fn on_console_message(
            &self,
            _b: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let message = message.map(|m| m.to_string()).unwrap_or_default();
            match message.strip_prefix(SELECTION) {
                Some(text) => {
                    with(|s| s.copied = Some(text.to_string()));
                    1
                }
                None => 0,
            }
        }

        fn on_cursor_change(
            &self,
            _b: Option<&mut Browser>,
            _cursor: ::std::os::raw::c_ulong,
            kind: CursorType,
            _custom: Option<&CursorInfo>,
        ) -> ::std::os::raw::c_int {
            with(|s| s.cursor = cursor_icon(kind));
            1
        }
    }
}

wrap_client! {
    struct Page;

    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> {
            Some(Render::new())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(Spans::new())
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(Requests::new())
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Titles::new())
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(Menus::new())
        }
    }
}

wrap_browser_process_handler! {
    struct Startup {
        url: String,
        client: RefCell<Option<Client>>,
    }

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let mut client = Page::new();
            let info = WindowInfo {
                windowless_rendering_enabled: 1,
                runtime_style: RuntimeStyle::ALLOY,
                ..Default::default()
            };
            let settings = BrowserSettings {
                windowless_frame_rate: 60,
                ..Default::default()
            };
            browser_host_create_browser(
                Some(&info),
                Some(&mut client),
                Some(&CefString::from(self.url.as_str())),
                Some(&settings),
                None,
                None,
            );
            *self.client.borrow_mut() = Some(client);
        }

        /// CEF's own message loop is ours to run, from the widget; this says when it next
        /// has something to do.
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            if let Some(ctx) = WAKE.get() {
                ctx.request_repaint_after(Duration::from_millis(delay_ms.max(0) as u64));
            }
        }
    }
}

wrap_app! {
    struct Host {
        url: String,
    }

    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(Startup::new(self.url.clone(), RefCell::new(None)))
        }
    }
}

/// A web page in the window. Make one when the window exists, draw it with [`WebView::ui`]
/// every frame.
pub struct WebView {
    texture: Option<egui::TextureHandle>,
    last: (i32, i32, f32),
    /// What CEF was last told, as `last`.
    sent: (i32, i32, f32),
    focus: bool,
    /// The last press: when, where and how many in a row.
    click: (Instant, egui::Pos2, i32),
    /// The press in progress was on something drawn over the page, and isn't the page's.
    swallowed: bool,
    /// The corners of the page's rectangle that are the window's, so the page doesn't paint
    /// over a rounded corner. Square until [`WebView::round`] says.
    corners: egui::CornerRadius,
    // Kept alive: CEF holds the pointer to it.
    _host: App,
}

impl WebView {
    /// Starts CEF and opens `config.url`. [`init`] must have run. The page appears once CEF
    /// has painted its first frame.
    pub fn new(ctx: &egui::Context, config: Config) -> Result<Self, String> {
        let _ = WAKE.set(ctx.clone());
        with(|s| {
            s.site = host_of(&config.url);
            s.scale = ctx.pixels_per_point();
        });
        let _ = std::fs::create_dir_all(&config.profile);
        let args = cef::args::Args::new();
        let focus = config.focus;
        let mut host = Host::new(config.url);
        let settings = Settings {
            no_sandbox: 1,
            windowless_rendering_enabled: 1,
            external_message_pump: 1,
            root_cache_path: CefString::from(config.profile.to_string_lossy().as_ref()),
            ..Default::default()
        };
        if initialize(
            Some(args.as_main_args()),
            Some(&settings),
            Some(&mut host),
            std::ptr::null_mut(),
        ) != 1
        {
            return Err("CEF didn't start: is libcef.so beside the binary?".into());
        }
        Ok(Self {
            texture: None,
            last: (0, 0, 0.0),
            sent: (0, 0, 0.0),
            focus,
            click: (Instant::now(), egui::Pos2::ZERO, 0),
            swallowed: false,
            corners: egui::CornerRadius::ZERO,
            _host: host,
        })
    }

    /// The page's title when it has changed since this was last asked.
    pub fn take_title(&self) -> Option<String> {
        with(|s| s.title.take())
    }

    /// Whether the page's browser has been closed.
    pub fn closed(&self) -> bool {
        with(|s| s.closed)
    }

    /// Navigates the page to `url`. `false` when CEF hasn't made the page yet (it does so a
    /// moment after [`WebView::new`]): ask again on a later frame.
    pub fn load(&self, url: &str) -> bool {
        let Some(frame) = browser().and_then(|b| b.main_frame()) else {
            return false;
        };
        frame.load_url(Some(&CefString::from(url)));
        true
    }

    /// Rounds the page's corners by `corners`, for a view that fills the bottom of a window
    /// with rounded corners: the page is drawn inside them, not square over them.
    pub fn round(&mut self, corners: egui::CornerRadius) {
        self.corners = corners;
    }

    /// Runs CEF, draws the page into the space left and forwards the input in it.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let ctx = ui.ctx().clone();
        do_message_loop_work();
        if let Some((mut bgra, w, h)) = with(|s| s.frame.take()) {
            for p in bgra.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            let image = egui::ColorImage::from_rgba_premultiplied([w, h], &bgra);
            match &mut self.texture {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.texture = Some(ctx.load_texture(
                        "patina-webview",
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
        }
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let scale = ctx.pixels_per_point();
        let size = (rect.width() as i32, rect.height() as i32);
        if (size.0, size.1, scale) != self.last {
            self.last = (size.0, size.1, scale);
            with(|s| {
                s.size = size;
                s.scale = scale;
            });
        }
        // The window's colour until the page's first frame: a view is never a hole in the window.
        ui.painter()
            .rect_filled(rect, self.corners, ui.visuals().panel_fill);
        if let Some(t) = &self.texture {
            // A textured rectangle, which epaint rounds as it does a fill; an image is square.
            ui.painter().add(
                egui::epaint::RectShape::filled(rect, self.corners, egui::Color32::WHITE)
                    .with_texture(
                        t.id(),
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    ),
            );
        }
        let Some(host) = browser().and_then(|b| b.host()) else {
            return response;
        };
        // CEF only learns the size and scale when told, and the browser may not exist until a
        // few frames in: so the latest are sent once it does, and whenever they change.
        if self.sent != self.last {
            self.sent = self.last;
            host.notify_screen_info_changed();
            host.was_resized();
        }
        // CEF forgets a zoom when the origin changes, so it is checked every frame.
        let zoom = (scale as f64).ln() / 1.2f64.ln();
        if (host.zoom_level() - zoom).abs() > 0.001 {
            host.set_zoom_level(zoom);
        }
        if std::mem::take(&mut self.focus) || response.clicked() || response.drag_started() {
            response.request_focus();
        }
        // Tab, the arrows and Escape are the page's while it has the keyboard.
        if response.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
        }
        let keys = response.has_focus();
        let window_focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        host.set_focus((keys && window_focused) as i32);
        if response.hovered() {
            ctx.set_cursor_icon(with(|s| s.cursor));
        }
        let mods = ctx.input(|i| i.modifiers);
        let held = ctx.input(buttons);
        let at = |p: egui::Pos2, m: &egui::Modifiers| MouseEvent {
            x: ((p.x - rect.min.x) * scale) as i32,
            y: ((p.y - rect.min.y) * scale) as i32,
            modifiers: flags(m) | held,
        };
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::PointerMoved(p) if response.hovered() || response.dragged() => {
                    host.send_mouse_move_event(Some(&at(p, &mods)), 0)
                }
                egui::Event::PointerGone => host.send_mouse_move_event(
                    Some(&MouseEvent {
                        x: 0,
                        y: 0,
                        modifiers: 0,
                    }),
                    1,
                ),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } if rect.contains(pos) || !pressed => {
                    // A click on the menu (or anything else drawn over the page) isn't the page's:
                    // it would clear the selection Copy is about to take.
                    if pressed {
                        self.swallowed = ctx.layer_id_at(pos).is_some_and(|l| l != ui.layer_id());
                    }
                    if self.swallowed {
                        continue;
                    }
                    let kind = match button {
                        egui::PointerButton::Primary => MouseButtonType::LEFT,
                        egui::PointerButton::Middle => MouseButtonType::MIDDLE,
                        _ => MouseButtonType::RIGHT,
                    };
                    // Two clicks close together are a double click (a word is selected), three a
                    // triple (a paragraph).
                    if pressed {
                        let again = self.click.0.elapsed() < Duration::from_millis(500)
                            && self.click.1.distance(pos) < 5.0;
                        self.click = (
                            Instant::now(),
                            pos,
                            if again { self.click.2 % 3 + 1 } else { 1 },
                        );
                    }
                    host.send_mouse_click_event(
                        Some(&at(pos, &modifiers)),
                        kind,
                        (!pressed) as i32,
                        self.click.2,
                    );
                }
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } => {
                    let k = if unit == egui::MouseWheelUnit::Line {
                        40.0
                    } else {
                        1.0
                    };
                    if let Some(p) = ctx.pointer_latest_pos().filter(|_| response.hovered()) {
                        host.send_mouse_wheel_event(
                            Some(&at(p, &modifiers)),
                            (delta.x * k) as i32,
                            (delta.y * k) as i32,
                        );
                    }
                }
                egui::Event::Key {
                    key,
                    pressed,
                    modifiers,
                    ..
                } if keys => {
                    let code = key_code(key);
                    if code == 0 {
                        continue;
                    }
                    let down = KeyEvent {
                        size: std::mem::size_of::<sys::_cef_key_event_t>(),
                        type_: if pressed {
                            KeyEventType::RAWKEYDOWN
                        } else {
                            KeyEventType::KEYUP
                        },
                        modifiers: flags(&modifiers),
                        windows_key_code: code,
                        native_key_code: code,
                        is_system_key: 0,
                        character: 0,
                        unmodified_character: 0,
                        focus_on_editable_field: 0,
                    };
                    host.send_key_event(Some(&down));
                    if pressed && key == egui::Key::Enter {
                        host.send_key_event(Some(&KeyEvent {
                            type_: KeyEventType::CHAR,
                            character: 13,
                            unmodified_character: 13,
                            ..down
                        }));
                    }
                }
                egui::Event::Text(text) | egui::Event::Paste(text) if keys => {
                    for c in text.replace('\n', "\r").encode_utf16() {
                        host.send_key_event(Some(&KeyEvent {
                            size: std::mem::size_of::<sys::_cef_key_event_t>(),
                            type_: KeyEventType::CHAR,
                            modifiers: 0,
                            windows_key_code: c as i32,
                            native_key_code: c as i32,
                            is_system_key: 0,
                            character: c,
                            unmodified_character: c,
                            focus_on_editable_field: 0,
                        }));
                    }
                }
                // Copy and Cut: the selection goes to the desktop's clipboard (CEF's own isn't
                // shared with it), once the page has said what it is.
                egui::Event::Copy if keys => ask_selection(false),
                egui::Event::Cut if keys => ask_selection(true),
                _ => {}
            }
        }
        if let Some(text) = with(|s| s.copied.take()).filter(|t| !t.is_empty()) {
            ctx.copy_text(text);
        }
        let menu = with(|s| s.menu.clone());
        let mut pick = None;
        crate::menu::context(&response, |ui| {
            let mut item = |ui: &mut egui::Ui, enabled: bool, label: String, pick_: Pick| {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                    pick = Some(pick_);
                    ui.close();
                }
            };
            if menu.editable {
                item(
                    ui,
                    !menu.selection.is_empty(),
                    crate::fl!("edit-cut"),
                    Pick::Cut,
                );
            }
            item(
                ui,
                !menu.selection.is_empty(),
                crate::fl!("edit-copy"),
                Pick::Copy,
            );
            if menu.editable {
                item(ui, true, crate::fl!("edit-paste"), Pick::Paste);
            }
            if !menu.link.is_empty() {
                item(ui, true, crate::fl!("edit-copy-link"), Pick::CopyLink);
            }
            item(ui, true, crate::fl!("edit-select-all"), Pick::SelectAll);
        });
        let frame = browser().and_then(|b| b.focused_frame().or_else(|| b.main_frame()));
        match pick {
            // Copy hands the text to the desktop's clipboard itself: CEF's own isn't shared.
            Some(Pick::Copy) => ctx.copy_text(menu.selection),
            Some(Pick::CopyLink) => ctx.copy_text(menu.link),
            Some(Pick::Cut) => {
                ctx.copy_text(menu.selection);
                if let Some(f) = frame {
                    f.del();
                }
            }
            Some(Pick::Paste) => {
                response.request_focus();
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            Some(Pick::SelectAll) => {
                if let Some(f) = frame {
                    f.select_all();
                }
            }
            None => {}
        }
        response
    }
}

/// Has the page say what it has selected, for the clipboard; `cut` also removes it from a field.
fn ask_selection(cut: bool) {
    if let Some(f) = browser().and_then(|b| b.focused_frame()) {
        f.execute_java_script(Some(&CefString::from(ASK_SELECTION)), None, 0);
        if cut {
            f.cut();
        }
    }
}

/// What the page's right-click menu was asked for.
enum Pick {
    Cut,
    Copy,
    Paste,
    CopyLink,
    SelectAll,
}

impl Drop for WebView {
    /// Closes the page and waits, for up to a second, for CEF to finish with it before
    /// shutting CEF down.
    fn drop(&mut self) {
        if let Some(host) = browser().and_then(|b| b.host()) {
            host.close_browser(1);
        }
        let until = Instant::now() + Duration::from_secs(1);
        while !with(|s| s.closed) && Instant::now() < until {
            do_message_loop_work();
            std::thread::sleep(Duration::from_millis(5));
        }
        shutdown();
    }
}

/// CEF's modifier flags: shift 2, control 4, alt 8.
fn flags(m: &egui::Modifiers) -> u32 {
    (if m.shift { 2 } else { 0 }) | (if m.ctrl { 4 } else { 0 }) | (if m.alt { 8 } else { 0 })
}

/// CEF's flags for the mouse buttons held: left 16, middle 32, right 64. A move without the left
/// one is a hover to the page, so a drag that doesn't carry it selects nothing.
fn buttons(i: &egui::InputState) -> u32 {
    use egui::PointerButton::*;
    (if i.pointer.button_down(Primary) {
        16
    } else {
        0
    }) | (if i.pointer.button_down(Middle) { 32 } else { 0 })
        | (if i.pointer.button_down(Secondary) {
            64
        } else {
            0
        })
}

/// The Windows virtual-key code CEF wants for `key`, or 0 for one it has none for.
fn key_code(key: egui::Key) -> i32 {
    use egui::Key::*;
    match key {
        Backspace => 8,
        Tab => 9,
        Enter => 13,
        Escape => 27,
        Space => 32,
        PageUp => 33,
        PageDown => 34,
        End => 35,
        Home => 36,
        ArrowLeft => 37,
        ArrowUp => 38,
        ArrowRight => 39,
        ArrowDown => 40,
        Delete => 46,
        k => {
            let name = k.name();
            match name.chars().next() {
                Some(c) if name.len() == 1 => c.to_ascii_uppercase() as i32,
                _ => 0,
            }
        }
    }
}
