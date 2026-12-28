//! Several equal windows in one process (ADR-0050).
//!
//! eframe has one window that the others hang off: closing it ends the app.
//! That doesn't suit an app whose tabs can be dragged out into windows of
//! their own, where any window may be the first to close and what's in a tab
//! (a running shell, unsaved text) can't be handed to another process. Here
//! each window is an eframe app of its own, with its own `egui::Context`, and
//! they share the thread and the event loop, so one can give another anything
//! by value:
//!
//! ```no_run
//! use patina::frame::windows;
//! # struct App; struct Tab;
//! # impl App {
//! #     fn new(_: &eframe::CreationContext<'_>) -> Self { App }
//! #     fn with_tab(_: &eframe::CreationContext<'_>, _: Tab) -> Self { App }
//! # }
//! # impl eframe::App for App { fn ui(&mut self, _: &mut egui::Ui, _: &mut eframe::Frame) {} }
//! # fn options() -> eframe::NativeOptions { Default::default() }
//! # fn detach(tab: Tab) {
//! // where a tab was dropped outside the window (`TabStrip::detachable`):
//! windows::open("app", options(), Box::new(|cc| Ok(Box::new(App::with_tab(cc, tab)))));
//! # }
//! // in main, in place of eframe::run_native:
//! windows::run_native("app", options(), Box::new(|cc| Ok(Box::new(App::new(cc)))));
//! ```
//!
//! What moves must let go of the old window's `Context`: textures and laid-out
//! text belong to it, and a thread that calls `request_repaint` on it wakes the
//! wrong window.
//!
//! Only on Linux and FreeBSD so far ([`available`]); elsewhere [`run_native`] is
//! eframe's. An immediate viewport (`show_viewport_immediate`) is drawn by the
//! window opened last, so an app with several windows uses deferred ones.

/// Whether [`open`] can open another window: the app was started by
/// [`run_native`], on a system it does this on. Offer to detach a tab only
/// where it can.
pub fn available() -> bool {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return host::running();
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    false
}

/// Opens another window, as `eframe::run_native` would, once this frame is
/// done. The app runs until its last window closes.
///
/// # Panics
/// Where windows aren't [`available`], since what `creator` holds would be lost.
pub fn open(name: &str, options: eframe::NativeOptions, creator: eframe::AppCreator<'static>) {
    assert!(available(), "patina: no windows::run_native to open in");
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    host::open(name, options, creator);
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let _ = (name, options, creator);
}

/// Whether a window can open in the pointer's hold, with the button still down
/// from another's: the desktop has version 2 of `patina-window-v1`, as the Patina
/// desktop does.
pub(crate) fn can_hold() -> bool {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return host::running() && holding::available();
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    false
}

/// The window [`open`]ed next, before this frame is done, is to be held by the
/// pointer at `point` of it, in the window's logical pixels, and move with it
/// until the button is let go. `ctx`'s window, where the button went down, is
/// done with the pointer.
pub(crate) fn hold(ctx: &egui::Context, point: egui::Pos2) {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    host::HOLDING.set(Some((point.x.round() as i32, point.y.round() as i32)));
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let _ = point;
    super::pointer_taken(ctx);
}

/// The size for a window [`open`]ed from `ctx`'s: the same, but `usual` where
/// that one fills the screen.
pub fn size(ctx: &egui::Context, usual: egui::Vec2) -> egui::Vec2 {
    let fills = ctx.input(|i| {
        let window = i.viewport();
        window.maximized == Some(true) || window.fullscreen == Some(true)
    });
    if fills {
        usual
    } else {
        ctx.content_rect().size() * ctx.zoom_factor()
    }
}

/// Closes every window once this frame is done, shown or not (a hidden one
/// draws no frame to close itself in). Each app is saved and dropped as when
/// its own window closes; nothing is asked. Does nothing where windows aren't
/// [`available`].
pub fn quit() {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    host::quit();
}

/// Whether every window is closing, by [`quit`] or because the desktop has gone,
/// for an app that keeps its windows for next time then but not when the user
/// closes one of them.
pub fn quitting() -> bool {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return host::quitting();
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    false
}

/// `eframe::run_native`, for an app that can [`open`] more windows. Returns
/// when the last one has closed.
pub fn run_native(
    name: &str,
    options: eframe::NativeOptions,
    creator: eframe::AppCreator<'_>,
) -> eframe::Result {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return host::run_native(name, options, creator);
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    eframe::run_native(name, options, creator)
}

/// Asks the compositor to put a new window in the pointer's hold.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod holding {
    use std::cell::RefCell;

    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_backend::sys::client::{Backend, ObjectId};
    use wayland_client::{
        Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
        globals::{GlobalListContents, registry_queue_init},
        protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
    };

    use super::super::protocol::patina_window_manager_v1::PatinaWindowManagerV1;

    struct Client;

    thread_local! {
        /// On the toolkit's connection, which is never closed (`run_native`).
        static MANAGER: RefCell<Option<(Connection, PatinaWindowManagerV1)>> =
            const { RefCell::new(None) };
    }

    pub(super) fn available() -> bool {
        MANAGER.with_borrow(Option::is_some)
    }

    /// Looks for the protocol, once the first window has given the display.
    pub(super) fn find(cc: &eframe::CreationContext<'_>) {
        let Ok(RawDisplayHandle::Wayland(display)) = cc.display_handle().map(|d| d.as_raw()) else {
            return;
        };
        // SAFETY: the event loop's display, which is never disconnected.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let Ok((globals, queue)) = registry_queue_init::<Client>(&conn) else {
            return;
        };
        let manager = globals.bind::<PatinaWindowManagerV1, _, _>(&queue.handle(), 2..=2, ());
        if let Ok(manager) = manager {
            MANAGER.set(Some((conn, manager)));
        }
    }

    /// Before the window's first frame.
    pub(super) fn ask(cc: &eframe::CreationContext<'_>, (x, y): (i32, i32)) {
        let Ok(RawWindowHandle::Wayland(window)) = cc.window_handle().map(|w| w.as_raw()) else {
            return;
        };
        MANAGER.with_borrow(|manager| {
            let Some((conn, manager)) = manager else {
                return;
            };
            // SAFETY: the surface of the window being made, on this connection.
            let id = unsafe {
                ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast())
            };
            if let Ok(surface) = id.and_then(|id| WlSurface::from_id(conn, id)) {
                manager.set_held(&surface, x, y);
                let _ = conn.flush();
            }
        });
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

    delegate_noop!(Client: PatinaWindowManagerV1);
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod host {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use eframe::{EframeWinitApplication, UserEvent};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::{
        application::ApplicationHandler,
        event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
        platform::run_on_demand::EventLoopExtRunOnDemand,
        window::WindowId,
    };

    /// A window asked for, to be made once the event loop is out of its run.
    struct Opening {
        name: String,
        options: eframe::NativeOptions,
        creator: eframe::AppCreator<'static>,
        /// The point of it to open under the pointer, held.
        held: Option<(i32, i32)>,
    }

    thread_local! {
        /// The next window opened in this frame is to be held (`super::hold`).
        pub(super) static HOLDING: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
        static RUNNING: Cell<bool> = const { Cell::new(false) };
        static QUITTING: Cell<bool> = const { Cell::new(false) };
        static OPENING: RefCell<Vec<Opening>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn running() -> bool {
        RUNNING.get()
    }

    pub(super) fn quitting() -> bool {
        QUITTING.get()
    }

    pub(super) fn quit() {
        QUITTING.set(running());
    }

    pub(super) fn open(
        name: &str,
        options: eframe::NativeOptions,
        creator: eframe::AppCreator<'static>,
    ) {
        OPENING.with_borrow_mut(|o| {
            o.push(Opening {
                name: name.into(),
                options,
                creator,
                held: HOLDING.take(),
            })
        });
    }

    pub(super) fn run_native(
        name: &str,
        mut options: eframe::NativeOptions,
        creator: eframe::AppCreator<'_>,
    ) -> eframe::Result {
        let mut builder = EventLoop::with_user_event();
        if let Some(hook) = options.event_loop_builder.take() {
            hook(&mut builder);
        }
        // Never dropped: that disconnects the display, which the threads taking
        // drops (`frame::drops`) still read. The process is about to end anyway,
        // and winit makes only one event loop in it.
        let event_loop: &'static mut EventLoop<UserEvent> = Box::leak(Box::new(builder.build()?));
        let creator: eframe::AppCreator<'_> = Box::new(|cc| {
            super::holding::find(cc);
            creator(cc)
        });
        let first = Hosted::create(name, options, creator, None, event_loop);
        // eframe keeps an error of its own to itself here: the app never being
        // made is how one at the start shows.
        let made = first.window.clone();
        let mut host = Host::default();
        host.windows.push(first);
        RUNNING.set(true);
        let ran = loop {
            if let Err(e) = event_loop.run_app_on_demand(&mut host) {
                break Err(e);
            }
            // A window can only be made with the event loop itself in hand,
            // which it isn't while it runs: it was stopped for this.
            if QUITTING.take() {
                OPENING.take();
            }
            for o in OPENING.take() {
                host.windows.push(Hosted::create(
                    &o.name, o.options, o.creator, o.held, event_loop,
                ));
            }
            if host.windows.is_empty() {
                break Ok(());
            }
        };
        RUNNING.set(false);
        OPENING.take();
        ran?;
        if made.get().is_some() {
            Ok(())
        } else {
            Err(eframe::Error::AppCreation(
                "the window couldn't be opened; the log says why".into(),
            ))
        }
    }

    /// One window's eframe.
    struct Hosted<'a> {
        app: EframeWinitApplication<'a>,
        /// Its window's id, once the app has been made.
        window: Rc<Cell<Option<u64>>>,
        /// It has made its window.
        started: bool,
        focused: bool,
        /// When it next wants to run. eframe sets the event loop's own, so
        /// each is kept apart and the loop is given the soonest.
        flow: ControlFlow,
        /// It asked the event loop to exit: its window has closed.
        over: bool,
    }

    impl<'a> Hosted<'a> {
        fn create(
            name: &str,
            options: eframe::NativeOptions,
            creator: eframe::AppCreator<'a>,
            held: Option<(i32, i32)>,
            event_loop: &EventLoop<UserEvent>,
        ) -> Self {
            let window = Rc::new(Cell::new(None));
            let made = window.clone();
            let creator: eframe::AppCreator<'a> = Box::new(move |cc| {
                if let Some(point) = held {
                    super::holding::ask(cc, point);
                }
                let app = creator(cc)?;
                made.set(Some(id(cc)));
                Ok(app)
            });
            Self {
                app: eframe::create_native(name, options, creator, event_loop),
                window,
                started: false,
                focused: false,
                flow: ControlFlow::Wait,
                over: false,
            }
        }

        /// Lets eframe handle something, noting what it asks of the event loop.
        fn run(
            &mut self,
            on: &ActiveEventLoop,
            give: impl FnOnce(&mut EframeWinitApplication<'a>),
        ) {
            let exiting = on.exiting();
            on.set_control_flow(self.flow);
            give(&mut self.app);
            self.flow = on.control_flow();
            self.over |= !exiting && on.exiting();
        }
    }

    /// The window's id as winit makes it: its `wl_surface`'s address, or its X11
    /// id. Only used to tell which has the keyboard; 0 is none.
    fn id(cc: &eframe::CreationContext<'_>) -> u64 {
        match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Wayland(h)) => h.surface.as_ptr() as u64,
            #[allow(clippy::unnecessary_cast)] // a C long, 32 bits on some
            Ok(RawWindowHandle::Xlib(h)) => h.window as u64,
            Ok(RawWindowHandle::Xcb(h)) => h.window.get().into(),
            _ => 0,
        }
    }

    /// Every window's eframe, each given the events as if it were alone. An
    /// event for one window reaches all of them, and eframe ignores what is for
    /// a window it doesn't know.
    #[derive(Default)]
    struct Host<'a> {
        windows: Vec<Hosted<'a>>,
        /// The loop is stopping to be run again, not for good.
        pausing: bool,
    }

    impl Host<'_> {
        /// Gives an event to every window that has started, then
        /// [settles](Self::settle).
        fn each(
            &mut self,
            on: &ActiveEventLoop,
            mut give: impl FnMut(&mut EframeWinitApplication<'_>),
        ) {
            for w in self.windows.iter_mut().filter(|w| w.started) {
                w.run(on, &mut give);
            }
            self.settle(on);
        }

        /// Starts new windows, lets go of closed ones, and says when to wake.
        fn settle(&mut self, on: &ActiveEventLoop) {
            HOLDING.set(None);
            for w in self.windows.iter_mut().filter(|w| !w.started) {
                w.started = true;
                w.run(on, |app| app.resumed(on));
            }
            if QUITTING.get() {
                self.pausing = false;
                on.exit();
                return;
            }
            let before = self.windows.len();
            self.windows.retain_mut(|w| {
                if w.over {
                    // One that failed still has its app to end.
                    w.app.exiting(on);
                }
                !w.over
            });
            let closed = self.windows.len() < before;
            let opening = OPENING.with_borrow(|o| !o.is_empty());
            // eframe has asked the loop to exit for the one that closed, which
            // can't be taken back: with others open it's run again.
            if opening || (closed && !self.windows.is_empty()) {
                self.pausing = true;
                on.exit();
            }
            on.set_control_flow(soonest(self.windows.iter().map(|w| w.flow)));
        }
    }

    /// The control flow that wakes the loop in time for all of `flows`.
    fn soonest(flows: impl Iterator<Item = ControlFlow>) -> ControlFlow {
        flows.fold(ControlFlow::Wait, |a, b| match (a, b) {
            (ControlFlow::Poll, _) | (_, ControlFlow::Poll) => ControlFlow::Poll,
            (ControlFlow::WaitUntil(a), ControlFlow::WaitUntil(b)) => {
                ControlFlow::WaitUntil(a.min(b))
            }
            (ControlFlow::Wait, other) | (other, ControlFlow::Wait) => other,
        })
    }

    impl ApplicationHandler<UserEvent> for Host<'_> {
        fn new_events(&mut self, on: &ActiveEventLoop, cause: StartCause) {
            if cause == StartCause::Init {
                self.pausing = false;
            }
            for w in self.windows.iter_mut().filter(|w| w.started) {
                w.run(on, |app| app.new_events(on, cause));
            }
            on.set_control_flow(soonest(self.windows.iter().map(|w| w.flow)));
        }

        fn resumed(&mut self, on: &ActiveEventLoop) {
            // Sent each time the loop is run again: a window has it once.
            self.settle(on);
        }

        fn window_event(&mut self, on: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
            let key = u64::from(id);
            match event {
                WindowEvent::Focused(true) => {
                    for w in &mut self.windows {
                        w.focused = w.window.get() == Some(key);
                    }
                }
                WindowEvent::Destroyed => {
                    super::super::shadow::wayland::forget(key as usize);
                    super::super::drops::wayland::forget(key as usize);
                }
                _ => {}
            }
            self.each(on, |app| app.window_event(on, id, event.clone()));
        }

        fn user_event(&mut self, on: &ActiveEventLoop, event: UserEvent) {
            // Repaints name a viewport, and every window's own is the root one.
            // eframe drops a request whose frame number isn't its own, so the
            // window that asked repaints and the others rarely do.
            #[allow(unreachable_patterns)] // another variant is a feature of eframe's
            match event {
                UserEvent::RequestRepaint {
                    viewport_id,
                    when,
                    cumulative_pass_nr,
                } => self.each(on, |app| {
                    app.user_event(
                        on,
                        UserEvent::RequestRepaint {
                            viewport_id,
                            when,
                            cumulative_pass_nr,
                        },
                    )
                }),
                // What a screen reader asks, of the window it's reading.
                other => {
                    let i = self.windows.iter().position(|w| w.focused).unwrap_or(0);
                    if let Some(w) = self.windows.get_mut(i).filter(|w| w.started) {
                        w.run(on, |app| app.user_event(on, other));
                    }
                    self.settle(on);
                }
            }
        }

        fn device_event(&mut self, on: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
            self.each(on, |app| app.device_event(on, id, event.clone()));
        }

        fn about_to_wait(&mut self, on: &ActiveEventLoop) {
            self.each(on, |app| app.about_to_wait(on));
        }

        fn suspended(&mut self, on: &ActiveEventLoop) {
            self.each(on, |app| app.suspended(on));
        }

        fn exiting(&mut self, on: &ActiveEventLoop) {
            if !self.pausing {
                QUITTING.set(true);
                for w in &mut self.windows {
                    w.app.exiting(on);
                }
                self.windows.clear();
            }
        }

        fn memory_warning(&mut self, on: &ActiveEventLoop) {
            self.each(on, |app| app.memory_warning(on));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::{Duration, Instant};

        #[test]
        fn the_loop_wakes_for_whichever_window_is_first() {
            let now = Instant::now();
            let at = |s| ControlFlow::WaitUntil(now + Duration::from_secs(s));
            assert_eq!(soonest([].into_iter()), ControlFlow::Wait);
            assert_eq!(
                soonest([ControlFlow::Wait, at(2), at(1)].into_iter()),
                at(1)
            );
            assert_eq!(
                soonest([at(1), ControlFlow::Poll, ControlFlow::Wait].into_iter()),
                ControlFlow::Poll
            );
        }

        #[test]
        fn windows_need_the_host() {
            assert!(!super::super::available());
        }
    }
}
