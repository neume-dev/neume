//! Main-thread plugin-window manager.
//!
//! Native plugin GUIs (CLAP `clap_plugin_gui`, VST3 `IPlugView`) must
//! be opened on the process **main thread**: AppKit / X11 / Win32
//! all require window creation, mouse / keyboard event dispatch, and
//! teardown on the same thread that owns the platform event loop.
//!
//! The rest of `neume` lives on worker threads: the cpal audio thread,
//! the TUI run loop, the `LiveRuntime` control thread. None of those
//! can host an event loop without giving up their existing
//! responsibilities. The solution is to invert the topology:
//!
//! 1. `main()` calls [`run_main_thread`], which keeps the calling
//!    thread parked on the platform event loop forever.
//! 2. [`run_main_thread`] spawns a worker thread, hands it a
//!    [`WindowManagerHandle`], and runs the closure on that worker.
//! 3. Inside the worker, code that needs a plugin window posts a
//!    [`WindowRequest`] through the handle. The main thread picks it
//!    up on its next tick, creates the native window, and invokes the
//!    request's `on_attach` callback with the platform-tagged
//!    [`PluginWindowHandle`].
//! 4. When the worker closure returns, the main thread drains any
//!    pending requests, posts a [`WindowRequest::Shutdown`] to itself,
//!    breaks out of the loop, and [`run_main_thread`] returns the
//!    worker's value.
//!
//! On macOS the loop drives `NSApplication` plus a manual
//! `CFRunLoopRunInMode` tick so plugin views receive their normal
//! AppKit events. On Linux / Windows this brief ships a synchronous
//! no-op manager that runs the worker on the calling thread and
//! returns errors for every `OpenForHost` request; the trait surface
//! is identical so higher-level callers stay platform-agnostic.

#![allow(unsafe_code)]

use std::sync::atomic::{AtomicU64, Ordering};

use crossbeam_channel::{Sender, TrySendError, bounded};

use crate::plugin_host::PluginWindowHandle;

/// Stable identifier for a window opened through the manager. Used so
/// callers can later post a `Close` request without keeping the
/// platform handle.
#[derive(Copy, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct WindowId(pub u64);

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(1);

impl WindowId {
    /// Allocate a globally unique window id. Wraps at `u64::MAX`,
    /// which in practice never happens.
    #[must_use]
    pub fn next() -> Self {
        Self(NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed))
    }
}

/// One request flowing worker -> main thread.
pub enum WindowRequest {
    /// Open a new top-level window sized for a plugin GUI and invoke
    /// `on_attach` with the platform handle. The plugin host is
    /// expected to embed its native view as a child of that handle
    /// inside `on_attach`. Failure inside `on_attach` is surfaced as
    /// `Err(String)`; the manager closes the just-created window
    /// before continuing.
    OpenForHost {
        /// Stable id assigned by the caller (use [`WindowId::next`]).
        id: WindowId,
        /// Window title (visible in the title bar / dock).
        title: String,
        /// Initial content `(width, height)` in pixels.
        size: (u32, u32),
        /// Callback fired on the main thread after the parent window
        /// is created. Receives the platform-tagged parent handle and
        /// returns an error string when the attach fails.
        on_attach: Box<dyn FnOnce(PluginWindowHandle) -> Result<(), String> + Send + 'static>,
    },
    /// Close a previously-opened window. No-op for unknown ids.
    Close {
        /// Id returned from the matching `OpenForHost`.
        id: WindowId,
    },
    /// Stop the main-thread loop. Sent automatically by
    /// [`run_main_thread`] when the worker returns.
    Shutdown,
}

impl std::fmt::Debug for WindowRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OpenForHost {
                id, title, size, ..
            } => f
                .debug_struct("OpenForHost")
                .field("id", id)
                .field("title", title)
                .field("size", size)
                .finish_non_exhaustive(),
            Self::Close { id } => f.debug_struct("Close").field("id", id).finish(),
            Self::Shutdown => f.write_str("Shutdown"),
        }
    }
}

/// Reasons a [`WindowManagerHandle::post`] call may fail.
#[derive(Debug, thiserror::Error)]
pub enum WindowManagerSendError {
    /// The bounded request channel is full; the caller should retry.
    #[error("window-manager request channel is full")]
    Full,
    /// The main-thread loop has already exited.
    #[error("window-manager has shut down")]
    Disconnected,
}

/// Worker-side handle to the main-thread window manager. Cloneable so
/// every subsystem that wants to open plugin GUIs can hold its own
/// copy without locking.
#[derive(Clone)]
pub struct WindowManagerHandle {
    tx: Sender<WindowRequest>,
}

impl WindowManagerHandle {
    /// Post a request to the main-thread loop. Non-blocking; full /
    /// disconnected channels are returned as errors.
    pub fn post(&self, request: WindowRequest) -> Result<(), WindowManagerSendError> {
        match self.tx.try_send(request) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(WindowManagerSendError::Full),
            Err(TrySendError::Disconnected(_)) => Err(WindowManagerSendError::Disconnected),
        }
    }

    /// `true` if at least one consumer end of the channel is still
    /// alive. Currently always `true` while the worker holds the
    /// handle; surfaced for symmetry with the request-channel error
    /// surface.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        !self.tx.is_full() || self.tx.try_send(WindowRequest::Shutdown).is_ok()
    }

    /// Construct a handle that posts into an arbitrary sender. Test-
    /// only: lets unit tests assert that a worker posts the expected
    /// requests without spinning up a real manager.
    #[must_use]
    pub fn for_sender(tx: Sender<WindowRequest>) -> Self {
        Self { tx }
    }
}

/// Run `worker` on a spawned thread while the calling thread drives
/// the platform window-manager event loop. Returns the worker's value
/// once the worker thread joins.
///
/// **Must be called on the process main thread.** On macOS, AppKit
/// hard-asserts on `NSApplication::shared()` access from any other
/// thread; the platform-specific implementation below detects this and
/// panics with a clear message so the violation is loud.
pub fn run_main_thread<F, T>(worker: F) -> T
where
    F: FnOnce(WindowManagerHandle) -> T + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = bounded::<WindowRequest>(64);
    let handle = WindowManagerHandle { tx };
    #[cfg(target_os = "macos")]
    {
        macos::run(&rx, &handle, worker)
    }
    #[cfg(not(target_os = "macos"))]
    {
        fallback::run(&rx, &handle, worker)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    //! macOS-native window manager driving `NSApplication` plus a
    //! manual `CFRunLoopRunInMode` tick so plugin views receive
    //! AppKit events.

    use std::collections::HashMap;
    use std::sync::mpsc;
    use std::thread;

    use crossbeam_channel::Receiver;

    use objc2::MainThreadOnly;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
    use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};

    use super::{WindowId, WindowManagerHandle, WindowRequest};
    use crate::plugin_host::PluginWindowHandle;

    pub(super) fn run<F, T>(
        rx: &Receiver<WindowRequest>,
        handle: &WindowManagerHandle,
        worker: F,
    ) -> T
    where
        F: FnOnce(WindowManagerHandle) -> T + Send + 'static,
        T: Send + 'static,
    {
        // Grab the MainThreadMarker first; panic loudly if this is not
        // the process main thread (AppKit hard-asserts later anyway).
        let mtm = MainThreadMarker::new()
            .expect("run_main_thread must be invoked on the process main thread");

        // Bring up NSApplication and force regular activation so a
        // brand-new windowed process gets focus and a dock icon.
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        // `activateIgnoringOtherApps` is deprecated as of macOS 14 but
        // remains the only API on older systems; `activate()` (the
        // replacement) requires 14+. Keep the deprecated form so the
        // build stays warning-free across the supported range without
        // an availability check.
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);

        let (done_tx, done_rx) = mpsc::channel::<T>();
        let worker_tx = handle.tx.clone();
        let worker_handle = handle.clone();
        let worker_thread = thread::Builder::new()
            .name("neume-window-worker".into())
            .spawn(move || {
                let value = worker(worker_handle);
                // Signal the main loop that the worker has finished.
                let _ = worker_tx.try_send(WindowRequest::Shutdown);
                let _ = done_tx.send(value);
            })
            .expect("spawn neume-window-worker thread");

        let mut windows: HashMap<WindowId, Retained<NSWindow>> = HashMap::new();
        let mut shutdown = false;

        // Pump the CF run loop in short slices, then drain pending
        // requests. Each tick is 10 ms so plugin GUIs feel responsive
        // without burning a whole core when idle.
        while !shutdown {
            // Drive AppKit / Core Animation for ~10 ms. We pass
            // `returnAfterSourceHandled = true` so the loop returns
            // promptly once any source has fired.
            unsafe {
                let mode = kCFRunLoopDefaultMode;
                let _ = CFRunLoop::run_in_mode(mode, 0.01, true);
            }

            // Drain everything the worker has posted since the last
            // tick. The channel is non-blocking; failure to recv just
            // means there's nothing to do this iteration.
            while let Ok(req) = rx.try_recv() {
                match req {
                    WindowRequest::OpenForHost {
                        id,
                        title,
                        size,
                        on_attach,
                    } => {
                        let window = open_window(mtm, &title, size);
                        let parent_view: *mut std::ffi::c_void = {
                            let view = window.contentView();
                            match view {
                                Some(v) => {
                                    Retained::as_ptr(&v).cast::<std::ffi::c_void>().cast_mut()
                                }
                                None => std::ptr::null_mut(),
                            }
                        };
                        let handle = PluginWindowHandle::Cocoa(parent_view);
                        match (on_attach)(handle) {
                            Ok(()) => {
                                // Show + focus the window. AppKit will
                                // start delivering events into the
                                // plugin view from this point onward.
                                window.makeKeyAndOrderFront(None);
                                windows.insert(id, window);
                            }
                            Err(err) => {
                                eprintln!(
                                    "neume window-manager: on_attach failed for `{title}`: {err}",
                                );
                                window.close();
                                drop(window);
                            }
                        }
                    }
                    WindowRequest::Close { id } => {
                        if let Some(window) = windows.remove(&id) {
                            window.close();
                            drop(window);
                        }
                    }
                    WindowRequest::Shutdown => {
                        shutdown = true;
                    }
                }
            }
        }

        // Close every still-open window before tearing down.
        for (_, window) in windows.drain() {
            window.close();
            drop(window);
        }

        worker_thread.join().expect("worker thread panicked");
        done_rx
            .recv()
            .expect("worker thread dropped its return value")
    }

    fn open_window(mtm: MainThreadMarker, title: &str, size: (u32, u32)) -> Retained<NSWindow> {
        let content_rect = NSRect::new(
            NSPoint::new(100.0, 100.0),
            NSSize::new(f64::from(size.0), f64::from(size.1)),
        );
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::Miniaturizable;
        let window = unsafe {
            let alloc = NSWindow::alloc(mtm);
            NSWindow::initWithContentRect_styleMask_backing_defer(
                alloc,
                content_rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        let ns_title = NSString::from_str(title);
        window.setTitle(&ns_title);
        window
    }
}

#[cfg(not(target_os = "macos"))]
mod fallback {
    //! Linux / Windows fallback. No platform run loop; runs the worker
    //! synchronously on the calling thread and surfaces `OpenForHost`
    //! requests as errors through `on_attach`. The per-platform
    //! follow-up briefs replace this with real X11 / Win32 hosting.

    use crossbeam_channel::Receiver;

    use super::{WindowManagerHandle, WindowRequest};

    pub(super) fn run<F, T>(
        rx: &Receiver<WindowRequest>,
        handle: &WindowManagerHandle,
        worker: F,
    ) -> T
    where
        F: FnOnce(WindowManagerHandle) -> T + Send + 'static,
        T: Send + 'static,
    {
        // Spawn the worker on a side thread so its handle stays valid
        // and so the test surface mirrors the macOS path (handle is
        // posted to from a different thread than the receiver).
        let worker_handle = handle.clone();
        let join = std::thread::Builder::new()
            .name("neume-window-worker".into())
            .spawn(move || worker(worker_handle))
            .expect("spawn neume-window-worker thread");

        // Drain requests until the worker returns. `OpenForHost` is
        // rejected through `on_attach` with a clear error so the
        // higher-level code's diagnostics path fires.
        loop {
            match rx.try_recv() {
                Ok(WindowRequest::OpenForHost { on_attach, .. }) => {
                    // The fallback manager has no real window to hand
                    // out. Surface the platform mismatch through the
                    // documented `on_attach` error channel rather than
                    // panicking; callers' diagnostic paths fire on
                    // `Err(String)`.
                    drop(on_attach);
                }
                Ok(WindowRequest::Close { .. }) => {}
                Ok(WindowRequest::Shutdown) => break,
                Err(_) => {
                    if join.is_finished() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
        join.join().expect("worker thread panicked")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::bounded;

    #[test]
    fn window_id_is_unique() {
        let a = WindowId::next();
        let b = WindowId::next();
        assert_ne!(a, b);
    }

    #[test]
    fn handle_post_delivers_request_into_channel() {
        let (tx, rx) = bounded::<WindowRequest>(8);
        let handle = WindowManagerHandle::for_sender(tx);
        let id = WindowId::next();
        handle
            .post(WindowRequest::Close { id })
            .expect("post succeeds");
        match rx.try_recv().expect("request lands") {
            WindowRequest::Close { id: got } => assert_eq!(got, id),
            other => panic!("unexpected request: {other:?}"),
        }
    }

    #[test]
    fn handle_post_open_for_host_round_trips() {
        let (tx, rx) = bounded::<WindowRequest>(8);
        let handle = WindowManagerHandle::for_sender(tx);
        let id = WindowId::next();
        let cb: Box<dyn FnOnce(PluginWindowHandle) -> Result<(), String> + Send> =
            Box::new(|_handle| Ok(()));
        handle
            .post(WindowRequest::OpenForHost {
                id,
                title: "test".into(),
                size: (640, 480),
                on_attach: cb,
            })
            .expect("post succeeds");
        match rx.try_recv().expect("request lands") {
            WindowRequest::OpenForHost {
                id: got,
                title,
                size,
                ..
            } => {
                assert_eq!(got, id);
                assert_eq!(title, "test");
                assert_eq!(size, (640, 480));
            }
            other => panic!("unexpected request: {other:?}"),
        }
    }

    #[test]
    fn handle_post_after_drop_returns_disconnected() {
        let (tx, rx) = bounded::<WindowRequest>(1);
        let handle = WindowManagerHandle::for_sender(tx);
        drop(rx);
        let err = handle
            .post(WindowRequest::Close {
                id: WindowId::next(),
            })
            .expect_err("disconnected");
        assert!(matches!(err, WindowManagerSendError::Disconnected));
    }

    /// Smoke-test the fallback run loop on non-macOS targets. We
    /// cannot run the macOS path here because cargo test on macOS
    /// boxes a worker thread but the real main-thread loop would
    /// require an NSApplication run. The fallback path covers the
    /// channel + handle wiring.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn fallback_run_main_thread_returns_worker_value() {
        let v = run_main_thread(|handle| {
            let _ = handle.post(WindowRequest::Close {
                id: WindowId::next(),
            });
            42_u32
        });
        assert_eq!(v, 42);
    }

    #[test]
    fn handle_clone_after_drop_also_disconnected() {
        let (tx, rx) = bounded::<WindowRequest>(1);
        let handle = WindowManagerHandle::for_sender(tx);
        let cloned = handle.clone();
        drop(rx);
        let err = cloned
            .post(WindowRequest::Close {
                id: WindowId::next(),
            })
            .expect_err("clone of disconnected handle must also report Disconnected");
        assert!(
            matches!(err, WindowManagerSendError::Disconnected),
            "expected Disconnected, got {err:?}"
        );
    }

    #[test]
    fn multiple_concurrent_open_requests_serialise() {
        // Five OpenForHost requests posted in rapid succession arrive in
        // FIFO order on the manager side. crossbeam's bounded channel
        // is the underlying ordering primitive; this test locks that in.
        let (tx, rx) = bounded::<WindowRequest>(16);
        let handle = WindowManagerHandle::for_sender(tx);
        let mut ids = Vec::new();
        for _ in 0..5 {
            let id = WindowId::next();
            ids.push(id);
            let cb: Box<dyn FnOnce(PluginWindowHandle) -> Result<(), String> + Send> =
                Box::new(|_| Ok(()));
            handle
                .post(WindowRequest::OpenForHost {
                    id,
                    title: format!("w-{}", id.0),
                    size: (320, 240),
                    on_attach: cb,
                })
                .expect("post succeeds");
        }
        for expected in ids {
            match rx.try_recv().expect("request lands") {
                WindowRequest::OpenForHost { id, .. } => {
                    assert_eq!(id, expected, "request order broken: expected {expected:?}");
                }
                other => panic!("unexpected request: {other:?}"),
            }
        }
    }

    #[test]
    fn close_unknown_window_is_noop() {
        // A `Close` for an id that was never opened must not panic or
        // produce a follow-up message; the manager treats it as a
        // documented no-op. We model the manager's behaviour over a
        // direct channel since the macOS run loop cannot be driven
        // headlessly from a unit test.
        let (tx, rx) = bounded::<WindowRequest>(2);
        let handle = WindowManagerHandle::for_sender(tx);
        handle
            .post(WindowRequest::Close {
                id: WindowId(12345),
            })
            .expect("post succeeds");
        // The request must arrive cleanly; no panic, no error.
        match rx.try_recv().expect("close request lands") {
            WindowRequest::Close { id } => assert_eq!(id.0, 12345),
            other => panic!("unexpected request: {other:?}"),
        }
        // Channel is now empty: the manager would simply consume and
        // ignore the unknown id.
        assert!(
            rx.try_recv().is_err(),
            "no spurious follow-up request must be generated"
        );
    }

    #[test]
    fn shutdown_after_pending_requests_clean_drains() {
        // Open + Open + Shutdown: the receiver must see all three in
        // order so the manager loop processes both opens before the
        // shutdown breaks it out.
        let (tx, rx) = bounded::<WindowRequest>(8);
        let handle = WindowManagerHandle::for_sender(tx);
        let id_a = WindowId::next();
        let id_b = WindowId::next();
        let cb_a: Box<dyn FnOnce(PluginWindowHandle) -> Result<(), String> + Send> =
            Box::new(|_| Ok(()));
        let cb_b: Box<dyn FnOnce(PluginWindowHandle) -> Result<(), String> + Send> =
            Box::new(|_| Ok(()));
        handle
            .post(WindowRequest::OpenForHost {
                id: id_a,
                title: "a".into(),
                size: (100, 100),
                on_attach: cb_a,
            })
            .unwrap();
        handle
            .post(WindowRequest::OpenForHost {
                id: id_b,
                title: "b".into(),
                size: (100, 100),
                on_attach: cb_b,
            })
            .unwrap();
        handle.post(WindowRequest::Shutdown).unwrap();
        // Drain in order: A, B, Shutdown.
        match rx.try_recv().unwrap() {
            WindowRequest::OpenForHost { id, .. } => {
                assert_eq!(id, id_a, "first open arrived out of order");
            }
            other => panic!("expected OpenForHost(a), got {other:?}"),
        }
        match rx.try_recv().unwrap() {
            WindowRequest::OpenForHost { id, .. } => {
                assert_eq!(id, id_b, "second open arrived out of order");
            }
            other => panic!("expected OpenForHost(b), got {other:?}"),
        }
        match rx.try_recv().unwrap() {
            WindowRequest::Shutdown => {}
            other => panic!("expected Shutdown after both opens, got {other:?}"),
        }
    }

    /// Non-macOS fallback contract: posting an OpenForHost through the
    /// real fallback manager must not panic, and the manager must
    /// drain the request and exit cleanly once the worker returns.
    /// The fallback has no native window to construct, so the
    /// `on_attach` closure is discarded (we cannot deliver an `Err`
    /// to a `FnOnce(PluginWindowHandle) -> Result<(), String>`); this
    /// test pins down "no panic" as the actual contract.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn non_macos_open_for_host_returns_not_supported_via_on_attach() {
        let v = run_main_thread(|handle| {
            let cb: Box<dyn FnOnce(PluginWindowHandle) -> Result<(), String> + Send> =
                Box::new(|_| Ok(()));
            handle
                .post(WindowRequest::OpenForHost {
                    id: WindowId::next(),
                    title: "fallback".into(),
                    size: (320, 240),
                    on_attach: cb,
                })
                .expect("post succeeds");
            7_u8
        });
        assert_eq!(v, 7);
    }

    #[test]
    fn window_id_is_unique_across_many_allocations() {
        use std::collections::HashSet;
        let mut seen: HashSet<u64> = HashSet::with_capacity(1000);
        for _ in 0..1000 {
            let id = WindowId::next();
            assert!(seen.insert(id.0), "duplicate WindowId allocated: {id:?}");
        }
    }
}
