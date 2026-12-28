//! Text and files dragged in from other apps, on Wayland.
//!
//! winit doesn't take Wayland drops, so a window never hears of text
//! dragged from Firefox or files dragged from Nautilus. This takes them on
//! a connection of its own onto the window's display, as [`super::shadow`]
//! does, and gives them to egui: files as `dropped_files`, text as an
//! [`egui::Event::Paste`], which the focused text field inserts.
//!
//! An app wires it up with [`receive`] from `App::ui` (with eframe's
//! `Frame`, once per window; later calls do nothing) and [`super::release_grab`]
//! from `App::raw_input_hook`, which it already has and which hands over
//! what arrived.
//!
//! Files and Teleprinter take drops themselves and don't call this.

use egui::{DroppedFile, Event};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// Something dropped on the window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Incoming {
    /// Local files.
    Files(Vec<std::path::PathBuf>),
    Text(String),
}

fn queue_id() -> egui::Id {
    egui::Id::new("patina-drops-queue")
}

fn paste_id() -> egui::Id {
    egui::Id::new("patina-drops-paste")
}

type Queue = std::sync::Arc<std::sync::Mutex<Vec<Incoming>>>;

/// Starts taking drops for `window`. Does nothing on other systems than
/// Linux and FreeBSD on Wayland, or once it has started for this window.
pub fn receive(ctx: &egui::Context, window: &(impl HasWindowHandle + HasDisplayHandle)) {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    wayland::receive(ctx, window);
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let _ = (ctx, window);
}

/// Adds what has been dropped since the last frame to this frame's input.
/// Text is pasted a frame after it arrives, so a field that took focus
/// meanwhile has it by then.
pub(crate) fn deliver(ctx: &egui::Context, raw_input: &mut egui::RawInput) {
    if let Some(text) = ctx.data_mut(|d| d.remove_temp::<String>(paste_id())) {
        raw_input.events.push(Event::Paste(text));
    }
    let Some(queue) = ctx.data(|d| d.get_temp::<Queue>(queue_id())) else {
        return;
    };
    let incoming = std::mem::take(&mut *queue.lock().unwrap_or_else(|e| e.into_inner()));
    for item in incoming {
        match item {
            Incoming::Files(paths) => {
                raw_input
                    .dropped_files
                    .extend(paths.into_iter().map(|path| DroppedFile {
                        path: Some(path),
                        ..Default::default()
                    }))
            }
            Incoming::Text(text) => {
                ctx.data_mut(|d| d.insert_temp(paste_id(), text));
                ctx.request_repaint();
            }
        }
    }
}

/// The local files in a `text/uri-list`, leaving out comments and what
/// isn't a `file://` URI.
pub(crate) fn local_files(list: &str) -> Vec<std::path::PathBuf> {
    list.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.trim().strip_prefix("file://"))
        .map(|p| p.strip_prefix("localhost").unwrap_or(p))
        .filter(|p| p.starts_with('/'))
        .map(|p| std::path::PathBuf::from(percent_decode(p)))
        .collect()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What a drop of `list` (a `text/uri-list`) and `text` gives: local files
/// if the list names any, otherwise the text, or the list's own lines
/// (links dragged from a browser) if no text came with it.
pub(crate) fn incoming(list: Option<&str>, text: Option<&str>) -> Option<Incoming> {
    if let Some(list) = list {
        let files = local_files(list);
        if !files.is_empty() {
            return Some(Incoming::Files(files));
        }
    }
    let text = text
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            let links: Vec<&str> = list?
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .collect();
            (!links.is_empty()).then(|| links.join("\n"))
        })?;
    Some(Incoming::Text(text))
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(super) mod wayland {
    use std::collections::HashMap;
    use std::io::Read;
    use std::os::fd::AsFd;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_backend::sys::client::{Backend, ObjectId};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_data_device_manager::DndAction;
    use wayland_client::protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::WlDataDeviceManager,
        wl_data_offer::{self, WlDataOffer},
        wl_registry::WlRegistry,
        wl_seat::WlSeat,
        wl_surface::WlSurface,
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, event_created_child,
    };

    use super::{Queue, incoming, queue_id};

    const URI_LIST: &str = "text/uri-list";
    /// Text, in the order to ask for it.
    const TEXT: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
    /// More than this isn't taken, so a huge drag can't fill memory.
    const LIMIT: u64 = 8 << 20;

    /// Windows already started for, by their `wl_surface`, each with what tells
    /// its thread that it has closed.
    static DONE: Mutex<Option<HashMap<usize, Arc<AtomicBool>>>> = Mutex::new(None);

    /// `surface` is gone: a new window's may have its address.
    #[cfg(feature = "windows")]
    pub(in crate::frame) fn forget(surface: usize) {
        if let Some(closed) = DONE
            .lock()
            .unwrap()
            .as_mut()
            .and_then(|d| d.remove(&surface))
        {
            closed.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn receive(ctx: &egui::Context, window: &(impl HasWindowHandle + HasDisplayHandle)) {
        let (Ok(display), Ok(surface)) = (window.display_handle(), window.window_handle()) else {
            return;
        };
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) =
            (display.as_raw(), surface.as_raw())
        else {
            return;
        };
        let key = surface.surface.as_ptr() as usize;
        let closed = Arc::new(AtomicBool::new(false));
        {
            let mut done = DONE.lock().unwrap();
            let done = done.get_or_insert_default();
            if done.contains_key(&key) {
                return;
            }
            done.insert(key, closed.clone());
        }
        // SAFETY: the pointers come from the window's own handles, which are
        // alive as `window` is borrowed.
        let (display, surface) = (display.display.as_ptr(), surface.surface.as_ptr());
        if let Err(e) = unsafe { start(ctx, display, surface, closed) } {
            eprintln!("patina: no drops from other apps: {e}");
        }
    }

    /// What an offer holds and the action chosen for it.
    #[derive(Default)]
    struct OfferInfo {
        types: Mutex<Vec<String>>,
        action: Mutex<Option<DndAction>>,
    }

    struct State {
        window: WlSurface,
        queue: Queue,
        ctx: egui::Context,
        /// The drag over the window, if it's one we take.
        hover: Option<WlDataOffer>,
        closed: Arc<AtomicBool>,
    }

    /// # Safety
    /// `display` is a live `wl_display`, and `surface` a live `wl_surface` on it.
    unsafe fn start(
        ctx: &egui::Context,
        display: *mut std::ffi::c_void,
        surface: *mut std::ffi::c_void,
        closed: Arc<AtomicBool>,
    ) -> Result<(), String> {
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, mut events): (_, EventQueue<State>) =
            registry_queue_init(&conn).map_err(|e| e.to_string())?;
        let qh = events.handle();
        let manager: WlDataDeviceManager =
            globals.bind(&qh, 3..=3, ()).map_err(|e| e.to_string())?;
        let seat: WlSeat = globals.bind(&qh, 1..=7, ()).map_err(|e| e.to_string())?;
        let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }
            .map_err(|e| e.to_string())?;
        let window = WlSurface::from_id(&conn, id).map_err(|e| e.to_string())?;
        let _device = manager.get_data_device(&seat, &qh, ());

        let queue: Queue = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(queue_id(), Queue::default)
                .clone()
        });
        let mut state = State {
            window,
            queue,
            ctx: ctx.clone(),
            hover: None,
            closed,
        };
        events.roundtrip(&mut state).map_err(|e| e.to_string())?;
        std::thread::Builder::new()
            .name("drops".into())
            .spawn(move || {
                // Keeps the device and manager alive with the thread.
                let _keep = (_device, manager);
                while !state.closed.load(Ordering::Relaxed)
                    && events.blocking_dispatch(&mut state).is_ok()
                {}
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The type to take a drag of, if it offers one we can use.
    fn usable(types: &[String]) -> Option<&str> {
        let text = TEXT.iter().find(|t| types.iter().any(|o| o == *t));
        text.copied()
            .or_else(|| types.iter().any(|t| t == URI_LIST).then_some(URI_LIST))
    }

    /// `offer`'s data of type `mime`, as the other app gives it.
    fn read(offer: &WlDataOffer, conn: &Connection, mime: &str) -> Option<String> {
        let (reader, writer) = std::io::pipe().ok()?;
        offer.receive(mime.into(), writer.as_fd());
        drop(writer);
        conn.flush().ok()?;
        let mut bytes = Vec::new();
        reader.take(LIMIT).read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Reads what was dropped, on a thread, since the other app answers at
    /// its own pace, and queues it for the window.
    fn take(offer: WlDataOffer, conn: Connection, state: &State) {
        let types = offer
            .data::<OfferInfo>()
            .and_then(|i| i.types.lock().ok().map(|t| t.clone()))
            .unwrap_or_default();
        let accepted = offer
            .data::<OfferInfo>()
            .is_some_and(|i| i.action.lock().is_ok_and(|a| a.is_some()));
        let (queue, ctx) = (state.queue.clone(), state.ctx.clone());
        let _ = std::thread::Builder::new()
            .name("drops-read".into())
            .spawn(move || {
                let has = |m: &str| types.iter().any(|t| t == m);
                let list = has(URI_LIST)
                    .then(|| read(&offer, &conn, URI_LIST))
                    .flatten();
                let text = TEXT
                    .iter()
                    .find(|t| has(t))
                    .and_then(|t| read(&offer, &conn, t));
                if let Some(item) = incoming(list.as_deref(), text.as_deref()) {
                    queue.lock().unwrap_or_else(|e| e.into_inner()).push(item);
                    ctx.request_repaint();
                }
                if accepted {
                    offer.finish();
                }
                offer.destroy();
                let _ = conn.flush();
            });
    }

    impl Dispatch<WlDataDevice, ()> for State {
        fn event(
            state: &mut Self,
            _: &WlDataDevice,
            event: wl_data_device::Event,
            _: &(),
            conn: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_data_device::Event::Enter {
                    serial,
                    surface,
                    id: Some(offer),
                    ..
                } => {
                    let types = offer
                        .data::<OfferInfo>()
                        .and_then(|i| i.types.lock().ok().map(|t| t.clone()));
                    let mime = types.as_deref().and_then(usable).map(str::to_owned);
                    match mime {
                        Some(mime)
                            if surface == state.window && !state.closed.load(Ordering::Relaxed) =>
                        {
                            offer.accept(serial, Some(mime));
                            offer.set_actions(DndAction::Copy, DndAction::Copy);
                            state.hover = Some(offer);
                        }
                        _ => offer.destroy(),
                    }
                }
                wl_data_device::Event::Leave => {
                    if let Some(offer) = state.hover.take() {
                        offer.destroy();
                    }
                }
                wl_data_device::Event::Drop => {
                    if let Some(offer) = state.hover.take() {
                        take(offer, conn.clone(), state);
                    }
                }
                // The clipboard isn't ours.
                wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
                _ => {}
            }
        }

        event_created_child!(State, WlDataDevice, [
            wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, OfferInfo::default()),
        ]);
    }

    impl Dispatch<WlDataOffer, OfferInfo> for State {
        fn event(
            _: &mut Self,
            _: &WlDataOffer,
            event: wl_data_offer::Event,
            info: &OfferInfo,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_data_offer::Event::Offer { mime_type } => {
                    if let Ok(mut types) = info.types.lock() {
                        types.push(mime_type);
                    }
                }
                wl_data_offer::Event::Action {
                    dnd_action: WEnum::Value(action),
                } => {
                    if let Ok(mut chosen) = info.action.lock() {
                        *chosen = Some(action);
                    }
                }
                _ => {}
            }
        }
    }

    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: <WlRegistry as Proxy>::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    macro_rules! no_events {
        ($($t:ty),*) => {$(
            impl Dispatch<$t, ()> for State {
                fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
            }
        )*};
    }
    no_events!(WlDataDeviceManager, WlSeat, WlSurface);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_gives_its_local_files() {
        let list = "# from Nautilus\r\nfile:///home/a/b%20c.png\r\nhttps://example.com/x.png\r\nfile:///tmp/y\r\n";
        assert_eq!(
            local_files(list),
            [std::path::PathBuf::from("/home/a/b c.png"), "/tmp/y".into()]
        );
    }

    #[test]
    fn files_win_over_text() {
        let got = incoming(Some("file:///tmp/a\r\n"), Some("a"));
        assert_eq!(got, Some(Incoming::Files(vec!["/tmp/a".into()])));
    }

    #[test]
    fn dragged_text_is_text() {
        assert_eq!(
            incoming(None, Some("hello")),
            Some(Incoming::Text("hello".into()))
        );
    }

    #[test]
    fn a_dragged_link_with_no_text_is_its_address() {
        let got = incoming(Some("https://example.com/\r\n"), None);
        assert_eq!(got, Some(Incoming::Text("https://example.com/".into())));
    }

    #[test]
    fn nothing_dropped_is_nothing() {
        assert_eq!(incoming(None, Some("")), None);
    }

    #[test]
    fn text_is_pasted_the_frame_after_it_arrives() {
        let ctx = egui::Context::default();
        let queue: Queue = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(queue_id(), Queue::default)
                .clone()
        });
        queue.lock().unwrap().push(Incoming::Text("hi".into()));
        let mut first = egui::RawInput::default();
        deliver(&ctx, &mut first);
        assert!(first.events.is_empty());
        let mut second = egui::RawInput::default();
        deliver(&ctx, &mut second);
        assert_eq!(second.events, [Event::Paste("hi".into())]);
    }
}
