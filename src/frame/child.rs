//! A second window of an app's that says where it opens and has a shadow
//! (ADR-0048).
//!
//! On Wayland an app can't place its windows, and asks the compositor for its
//! shadow through the window's `wl_surface`. eframe gives that out for the
//! app's first window only, so a second one (egui's deferred viewport) could
//! do neither. [`run_native`], in place of eframe's, watches the windows as
//! they come and go, which is enough to reach them:
//!
//! ```no_run
//! use patina::frame::child::{self, Opens};
//! # let ctx = egui::Context::default();
//! # let (builder, custom) = (egui::ViewportBuilder::default(), true);
//! # let id = egui::ViewportId::from_hash_of("info");
//! // in main: child::run_native(name, options, creator)
//! ctx.show_viewport_deferred(id, patina::frame::viewport(builder, custom), move |ui, class| {
//!     child::opens(ui.ctx(), class, Opens::Centred);
//!     if custom {
//!         child::shadow(ui.ctx(), class);
//!     }
//!     // the window's contents
//! });
//! ```
//!
//! The window becomes a child of the one it was opened from through the
//! standard `xdg-foreign` protocol, which a desktop may use to place it over
//! that one and keep them together. The middle of the screen isn't something
//! the standard can ask for, so that goes through a protocol of Patina's own
//! (`protocols/patina-window-v1.xml`), which the Patina desktop has; another
//! desktop falls back to the first.
//!
//! Both do nothing for an immediate viewport, which is drawn before its window
//! can be reached, and anywhere but on Wayland, where
//! `ViewportBuilder::with_position` places a window.

/// Where a child window opens, if the desktop goes along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// Over the window it was opened from.
    OverParent,
    /// In the middle of the screen; over its parent on a desktop that can't be
    /// asked.
    Centred,
}

/// Says where this window opens, and whose child it is. Call it from the
/// window's own callback, with the class that was given to it, before anything
/// slow; it does its work once per window.
pub fn opens(ctx: &egui::Context, class: egui::ViewportClass, opens: Opens) {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    wayland::opens(ctx, class, opens);
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let _ = (ctx, class, opens);
}

/// Asks for this window's drop shadow, as [`super::shadow::request`] does for
/// the app's first. Call it from the window's own callback; it does its work
/// once per window. Skip it when the desktop draws the frame.
pub fn shadow(ctx: &egui::Context, class: egui::ViewportClass) {
    shadow_styled(ctx, class, super::shadow::Style::default());
}

/// [`shadow`], in `style`.
pub fn shadow_styled(ctx: &egui::Context, class: egui::ViewportClass, style: super::shadow::Style) {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    wayland::shadow(ctx, class, style);
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let _ = (ctx, class, style);
}

/// `eframe::run_native`, whose child windows can call [`opens`] and [`shadow`].
/// Off Wayland it is eframe's own.
pub fn run_native(
    name: &str,
    options: eframe::NativeOptions,
    creator: eframe::AppCreator<'_>,
) -> eframe::Result {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    if wayland::session() {
        return wayland::run_native(name, options, creator);
    }
    eframe::run_native(name, options, creator)
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod wayland {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::c_void;

    use egui::{ViewportClass, ViewportId};
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_backend::sys::client::{Backend, ObjectId};
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
        globals::{GlobalListContents, registry_queue_init},
        protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
    };
    use wayland_protocols::xdg::foreign::zv2::client::{
        zxdg_exported_v2::{self, ZxdgExportedV2},
        zxdg_exporter_v2::ZxdgExporterV2,
        zxdg_imported_v2::ZxdgImportedV2,
        zxdg_importer_v2::ZxdgImporterV2,
    };
    use winit::{
        application::ApplicationHandler,
        event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
        event_loop::{ActiveEventLoop, EventLoop},
        platform::run_on_demand::EventLoopExtRunOnDemand,
        window::WindowId,
    };

    use super::{super::shadow, Opens};
    use protocol::patina_window_manager_v1::{Opening, PatinaWindowManagerV1};

    /// Patina's own protocol, from its XML.
    #[allow(non_upper_case_globals, non_camel_case_types, unused, clippy::all)]
    mod protocol {
        use wayland_client;
        use wayland_client::protocol::*;

        pub mod __interfaces {
            use wayland_client::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("./protocols/patina-window-v1.xml");
        }
        use self::__interfaces::*;
        wayland_scanner::generate_client_code!("./protocols/patina-window-v1.xml");
    }

    /// Whether winit will choose Wayland: its own test.
    pub(super) fn session() -> bool {
        ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
    }

    /// The app's windows, by their `wl_surface`'s address.
    ///
    /// On Wayland winit makes a window's id from that address. It's how winit
    /// 0.30 is and not something it promises, so nothing is done with an id
    /// until the first window's has been seen to equal the address in its real
    /// handle (`trusted`).
    #[derive(Default)]
    struct Windows {
        display: Option<*mut c_void>,
        root: Option<usize>,
        trusted: bool,
        /// The window whose event is being handled.
        current: Option<usize>,
        by_viewport: HashMap<ViewportId, usize>,
        /// Those that have said where they open, with what keeps them their
        /// parent's.
        opened: HashMap<usize, Option<Link>>,
        asking: Option<Asking>,
    }

    thread_local! {
        static WINDOWS: RefCell<Windows> = RefCell::default();
        /// Kept, as eframe keeps its own: winit makes only one per process.
        static EVENT_LOOP: RefCell<Option<EventLoop<eframe::UserEvent>>> = const { RefCell::new(None) };
    }

    impl Windows {
        fn saw(&mut self, id: usize) {
            self.current = Some(id);
            if self.root == Some(id) {
                self.trusted = true;
            }
        }

        fn forget(&mut self, id: usize) {
            self.by_viewport.retain(|_, w| *w != id);
            if let Some(Some(link)) = self.opened.remove(&id) {
                link.imported.destroy();
                link.exported.destroy();
                if let Some(asking) = &self.asking {
                    let _ = asking.conn.flush();
                }
            }
            shadow::wayland::forget(id);
        }

        /// The display and the surface of the deferred viewport being drawn.
        fn drawing(&self, class: ViewportClass) -> Option<(*mut c_void, usize)> {
            // An immediate one is drawn during its parent's event.
            (class == ViewportClass::Deferred && self.trusted)
                .then_some((self.display?, self.current?))
        }
    }

    pub(super) fn opens(ctx: &egui::Context, class: ViewportClass, opens: Opens) {
        WINDOWS.with_borrow_mut(|w| {
            let Some((display, child)) = w.drawing(class) else {
                return;
            };
            if w.opened.contains_key(&child) {
                return;
            }
            w.by_viewport.insert(ctx.viewport_id(), child);
            let parent = w.by_viewport.get(&ctx.parent_viewport_id()).copied();
            let Some(parent) = parent.or(w.root) else {
                return;
            };
            // SAFETY: `display` is the event loop's, which is running, and both
            // windows are open: a closed one is forgotten.
            let link = unsafe { ask(&mut w.asking, display, parent, child, opens) };
            w.opened.insert(
                child,
                link.unwrap_or_else(|e| {
                    eprintln!("patina: a window can't say where it opens: {e}");
                    None
                }),
            );
        });
    }

    pub(super) fn shadow(_: &egui::Context, class: ViewportClass, style: shadow::Style) {
        if let Some((display, child)) = WINDOWS.with_borrow(|w| w.drawing(class)) {
            // SAFETY: as in `opens`.
            unsafe { shadow::wayland::once(display, child as *mut c_void, style) };
        }
    }

    /// What asks, on the toolkit's connection with an event queue of its own.
    struct Asking {
        conn: Connection,
        queue: EventQueue<Client>,
        foreign: Option<(ZxdgExporterV2, ZxdgImporterV2)>,
        manager: Option<PatinaWindowManagerV1>,
    }

    /// Alive while the child is its parent's.
    struct Link {
        exported: ZxdgExportedV2,
        imported: ZxdgImportedV2,
    }

    /// The handle the compositor last gave.
    #[derive(Default)]
    struct Client {
        handle: Option<String>,
    }

    impl Asking {
        /// # Safety
        /// `display` is a live `wl_display`, and outlives this.
        unsafe fn new(display: *mut c_void) -> Result<Self, String> {
            let backend = unsafe { Backend::from_foreign_display(display.cast()) };
            let conn = Connection::from_backend(backend);
            let (globals, queue) =
                registry_queue_init::<Client>(&conn).map_err(|e| e.to_string())?;
            let qh = queue.handle();
            let exporter = globals.bind::<ZxdgExporterV2, _, _>(&qh, 1..=1, ()).ok();
            let importer = globals.bind::<ZxdgImporterV2, _, _>(&qh, 1..=1, ()).ok();
            let manager = globals.bind(&qh, 1..=1, ()).ok();
            Ok(Self {
                conn,
                queue,
                foreign: exporter.zip(importer),
                manager,
            })
        }

        /// # Safety
        /// `address` is a live `wl_surface`'s on this connection.
        unsafe fn surface(&self, address: usize) -> Result<WlSurface, String> {
            let id = unsafe {
                ObjectId::from_ptr(WlSurface::interface(), (address as *mut c_void).cast())
            }
            .map_err(|e| e.to_string())?;
            WlSurface::from_id(&self.conn, id).map_err(|e| e.to_string())
        }
    }

    /// # Safety
    /// `display` is a live `wl_display` that outlives `asking`, and `parent`
    /// and `child` are live `wl_surface`s on it.
    unsafe fn ask(
        asking: &mut Option<Asking>,
        display: *mut c_void,
        parent: usize,
        child: usize,
        opens: Opens,
    ) -> Result<Option<Link>, String> {
        let asking = match asking {
            Some(asking) => asking,
            None => asking.insert(unsafe { Asking::new(display) }?),
        };
        let (parent, child) = unsafe { (asking.surface(parent)?, asking.surface(child)?) };
        if opens == Opens::Centred
            && let Some(manager) = &asking.manager
        {
            manager.set_opening(&child, Opening::Centred);
        }
        let mut link = None;
        if let Some((exporter, importer)) = &asking.foreign {
            let qh = asking.queue.handle();
            let exported = exporter.export_toplevel(&parent, &qh, ());
            let mut client = Client::default();
            asking
                .queue
                .roundtrip(&mut client)
                .map_err(|e| e.to_string())?;
            if let Some(handle) = client.handle {
                let imported = importer.import_toplevel(handle, &qh, ());
                imported.set_parent_of(&child);
                link = Some(Link { exported, imported });
            } else {
                exported.destroy();
            }
        }
        // Before the window's first buffer, which goes the same way.
        asking.conn.flush().map_err(|e| e.to_string())?;
        Ok(link)
    }

    impl Dispatch<WlRegistry, GlobalListContents> for Client {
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

    impl Dispatch<ZxdgExportedV2, ()> for Client {
        fn event(
            client: &mut Self,
            _: &ZxdgExportedV2,
            event: zxdg_exported_v2::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zxdg_exported_v2::Event::Handle { handle } = event {
                client.handle = Some(handle);
            }
        }
    }

    delegate_noop!(Client: ZxdgExporterV2);
    delegate_noop!(Client: ZxdgImporterV2);
    delegate_noop!(Client: ignore ZxdgImportedV2);
    delegate_noop!(Client: PatinaWindowManagerV1);

    pub(super) fn run_native(
        name: &str,
        mut options: eframe::NativeOptions,
        creator: eframe::AppCreator<'_>,
    ) -> eframe::Result {
        EVENT_LOOP.with_borrow_mut(|kept| {
            let event_loop = match kept {
                Some(event_loop) => event_loop,
                None => {
                    let mut builder = EventLoop::with_user_event();
                    if let Some(hook) = options.event_loop_builder.take() {
                        hook(&mut builder);
                    }
                    kept.insert(builder.build()?)
                }
            };
            // eframe keeps an error of its own to itself here and leaves: the
            // app never being made is how the ones at the start show.
            let made = Cell::new(false);
            let creator: eframe::AppCreator<'_> = Box::new(|cc| {
                first_window(cc);
                let app = creator(cc)?;
                made.set(true);
                Ok(app)
            });
            let ran = {
                let app = eframe::create_native(name, options, creator, event_loop);
                event_loop.run_app_on_demand(&mut Watching(app))
            };
            // While the display it's on is still there.
            WINDOWS.take();
            ran?;
            if made.get() {
                Ok(())
            } else {
                Err(eframe::Error::AppCreation(
                    "the window couldn't be opened; the log says why".into(),
                ))
            }
        })
    }

    /// Notes the app's first window, from its real handles.
    fn first_window(cc: &eframe::CreationContext<'_>) {
        let (Ok(display), Ok(window)) = (cc.display_handle(), cc.window_handle()) else {
            return;
        };
        if let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(window)) =
            (display.as_raw(), window.as_raw())
        {
            let root = window.surface.as_ptr() as usize;
            WINDOWS.with_borrow_mut(|w| {
                w.display = Some(display.display.as_ptr());
                w.root = Some(root);
                w.by_viewport.insert(ViewportId::ROOT, root);
            });
        }
    }

    /// eframe's application, with the window each event is for noted.
    struct Watching<A>(A);

    impl<T: 'static, A: ApplicationHandler<T>> ApplicationHandler<T> for Watching<A> {
        fn window_event(&mut self, on: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
            let surface = u64::from(id) as usize;
            let gone = matches!(event, WindowEvent::Destroyed);
            if !gone {
                WINDOWS.with_borrow_mut(|w| w.saw(surface));
            }
            self.0.window_event(on, id, event);
            WINDOWS.with_borrow_mut(|w| {
                w.current = None;
                if gone {
                    w.forget(surface);
                }
            });
        }

        fn new_events(&mut self, on: &ActiveEventLoop, cause: StartCause) {
            self.0.new_events(on, cause);
        }

        fn resumed(&mut self, on: &ActiveEventLoop) {
            self.0.resumed(on);
        }

        fn user_event(&mut self, on: &ActiveEventLoop, event: T) {
            self.0.user_event(on, event);
        }

        fn device_event(&mut self, on: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
            self.0.device_event(on, id, event);
        }

        fn about_to_wait(&mut self, on: &ActiveEventLoop) {
            self.0.about_to_wait(on);
        }

        fn suspended(&mut self, on: &ActiveEventLoop) {
            self.0.suspended(on);
        }

        fn exiting(&mut self, on: &ActiveEventLoop) {
            self.0.exiting(on);
        }

        fn memory_warning(&mut self, on: &ActiveEventLoop) {
            self.0.memory_warning(on);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_window_is_reached_only_once_ids_are_known_to_be_surfaces() {
            let mut w = Windows {
                display: Some(std::ptr::dangling_mut()),
                root: Some(0x10),
                ..Windows::default()
            };
            w.saw(0x20);
            assert_eq!(w.drawing(ViewportClass::Deferred), None, "root not seen");
            w.saw(0x10);
            w.saw(0x20);
            assert_eq!(w.drawing(ViewportClass::Deferred).unwrap().1, 0x20);
            assert_eq!(w.drawing(ViewportClass::Immediate), None);
        }

        #[test]
        fn a_window_at_a_closed_ones_address_is_new() {
            let mut w = Windows::default();
            w.opened.insert(0x20, None);
            w.by_viewport.insert(ViewportId::from_hash_of("info"), 0x20);
            w.forget(0x20);
            assert!(w.opened.is_empty() && w.by_viewport.is_empty());
        }
    }
}
