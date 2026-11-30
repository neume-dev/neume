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
//!    thread parked on the platform event loop until the worker finishes.
//! 2. [`run_main_thread`] spawns a worker thread, hands it a
//!    [`WindowManagerHandle`], and runs the closure on that worker.
//! 3. Inside the worker, code that needs a plugin window posts a
//!    [`WindowRequest`] through the handle. The main thread picks it
//!    up on its next tick, creates the native window, and invokes the
//!    request's `on_attach` callback with the platform-tagged
//!    [`PluginWindowHandle`].
//! 4. When the worker closure returns, an independent completion channel
//!    wakes the main-thread loop. The loop drains requests published before
//!    completion, tears down its windows, and [`run_main_thread`] returns the
//!    worker's value. A worker panic disconnects that same completion channel,
//!    so the manager still terminates and propagates the panic.
//!
//! On macOS the loop drives `NSApplication` plus a manual
//! `CFRunLoopRunInMode` tick so plugin views receive their normal
//! AppKit events. On Linux / Windows this brief ships a synchronous
//! fallback manager that reports no native parent and emits a typed
//! failure for every `OpenForHost` request. The trait
//! surface is identical so higher-level callers stay platform-agnostic.

#![allow(unsafe_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{
    self, Receiver as CompletionReceiver, TryRecvError as CompletionTryRecvError,
};
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender, TryRecvError, TrySendError, bounded};

use crate::plugin_host::{PluginHost, PluginWindowHandle};

/// Main-thread callback that releases the plugin editor before its parent.
pub type WindowDetach = Box<dyn Fn() -> Result<(), String> + Send + 'static>;

/// Main-thread callback that may resize the hidden parent before attaching
/// the editor. Receives `None` when native windows are unavailable. On
/// success the manager retains the returned detacher.
pub type WindowAttach = Box<
    dyn FnOnce(
            Option<PluginWindowHandle>,
            &mut dyn FnMut((u32, u32)),
        ) -> Result<WindowDetach, String>
        + Send
        + 'static,
>;

/// Stable identifier for a window opened through the manager. Used so
/// callers can later post a `Close` request without keeping the
/// platform handle.
#[derive(Copy, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct WindowId(pub u64);

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(1);

const WINDOW_REQUEST_CAPACITY: usize = 64;

/// Maximum number of window-manager events retained before later
/// outcomes are represented by one explicit overflow event.
pub const WINDOW_MANAGER_EVENT_CAPACITY: usize = 64;

impl WindowId {
    /// Allocate a globally unique window id. Wraps at `u64::MAX`,
    /// which in practice never happens.
    #[must_use]
    pub fn next() -> Self {
        Self(NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed))
    }
}

/// Request class carried by a [`WindowManagerEvent::Outcome`].
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WindowRequestKind {
    /// A request to create a parent window and attach a plugin view.
    OpenForHost,
    /// A request to close a manager-owned window.
    Close,
}

/// Compact reason a window request could not be completed.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WindowManagerErrorDisposition {
    /// The plugin host rejected the platform parent handle.
    AttachRejected,
    /// The host could not release the editor from its parent.
    DetachRejected,
    /// This build has no native window implementation for the platform.
    PlatformUnsupported,
}

/// Result of one window request after the manager handled it.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WindowRequestDisposition {
    /// The requested lifecycle transition completed.
    Succeeded,
    /// A close request named no manager-owned window.
    IgnoredUnknownWindow,
    /// The request failed for the enclosed stable reason.
    Failed(WindowManagerErrorDisposition),
}

/// Bounded, nonblocking evidence emitted by the window manager.
///
/// Outcomes preserve manager processing order. If the bounded event
/// channel fills, the manager retains its existing FIFO prefix and
/// coalesces the rejected event and all later events into one
/// [`Self::Overflow`] count. Normal publication resumes after the
/// consumer drains that prefix and observes the overflow marker.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WindowManagerEvent {
    /// Result of one request, with stable identity and request class.
    Outcome {
        /// Stable window identity supplied with the request.
        id: WindowId,
        /// Request class that produced this outcome.
        request: WindowRequestKind,
        /// Compact lifecycle result.
        disposition: WindowRequestDisposition,
    },
    /// Number of outcomes coalesced after the event channel filled.
    Overflow {
        /// Saturating count of outcomes not retained individually.
        dropped: u64,
    },
}

/// One request flowing worker -> main thread.
pub enum WindowRequest {
    /// Open a new top-level window sized for a plugin GUI and invoke
    /// `on_attach` with the platform handle. The plugin host is
    /// expected to embed its native view as a child of that handle
    /// inside `on_attach`. When `on_attach` returns an error, the
    /// manager closes the just-created window and emits a typed
    /// [`WindowManagerEvent::Outcome`].
    OpenForHost {
        /// Stable id assigned by the caller (use [`WindowId::next`]).
        id: WindowId,
        /// Window title (visible in the title bar / dock).
        title: String,
        /// Initial content `(width, height)` in pixels.
        size: (u32, u32),
        /// Main-thread attachment callback for the hidden parent window.
        on_attach: WindowAttach,
    },
    /// Close a previously-opened window. No-op for unknown ids.
    Close {
        /// Id returned from the matching `OpenForHost`.
        id: WindowId,
    },
    /// Close a window and release its retired plugin on the window thread.
    RetireHost {
        /// Previously attached editor.
        id: WindowId,
        /// Host moved out of a retired session.
        host: Box<dyn PluginHost>,
    },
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
            Self::RetireHost { id, .. } => f.debug_struct("RetireHost").field("id", id).finish(),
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
    event_rx: Receiver<WindowManagerEvent>,
    dropped_events: Arc<AtomicU64>,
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

    /// Transfer an attached host from the teardown worker to the window
    /// manager. The worker can wait for queue space because it holds no
    /// audio-world lock and the manager runs until the worker has drained.
    ///
    /// # Errors
    ///
    /// Returns an error if the manager has already shut down.
    pub fn retire_host(
        &self,
        id: WindowId,
        host: Box<dyn PluginHost>,
    ) -> Result<(), WindowManagerSendError> {
        self.tx
            .send(WindowRequest::RetireHost { id, host })
            .map_err(|_| WindowManagerSendError::Disconnected)
    }

    /// Return the next manager event without blocking.
    ///
    /// Cloned handles share one event stream. Applications should
    /// designate one clone as the drain owner when deterministic
    /// observation matters.
    pub fn try_next_event(&self) -> Option<WindowManagerEvent> {
        match self.event_rx.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => {
                let dropped = self.dropped_events.swap(0, Ordering::AcqRel);
                (dropped != 0).then_some(WindowManagerEvent::Overflow { dropped })
            }
        }
    }

    /// Construct a handle that posts into an arbitrary sender. Test-
    /// only: lets unit tests assert that a worker posts the expected
    /// requests without spinning up a real manager.
    #[must_use]
    pub fn for_sender(tx: Sender<WindowRequest>) -> Self {
        let (event_tx, event_rx) = bounded(1);
        drop(event_tx);
        Self {
            tx,
            event_rx,
            dropped_events: Arc::new(AtomicU64::new(0)),
        }
    }
}

#[cfg_attr(target_os = "macos", derive(Clone))]
struct WindowEventPublisher {
    tx: Sender<WindowManagerEvent>,
    dropped_events: Arc<AtomicU64>,
}

impl WindowEventPublisher {
    fn publish(&self, event: WindowManagerEvent) {
        if self.dropped_events.load(Ordering::Acquire) != 0 {
            self.increment_dropped();
            return;
        }
        match self.tx.try_send(event) {
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.increment_dropped();
            }
        }
    }

    fn outcome(
        &self,
        id: WindowId,
        request: WindowRequestKind,
        disposition: WindowRequestDisposition,
    ) {
        self.publish(WindowManagerEvent::Outcome {
            id,
            request,
            disposition,
        });
    }

    fn increment_dropped(&self) {
        let _ = self
            .dropped_events
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                Some(count.saturating_add(1))
            });
    }
}

fn channels(
    request_capacity: usize,
    event_capacity: usize,
) -> (
    Receiver<WindowRequest>,
    WindowManagerHandle,
    WindowEventPublisher,
) {
    let (tx, rx) = bounded(request_capacity);
    let (event_tx, event_rx) = bounded(event_capacity);
    let dropped_events = Arc::new(AtomicU64::new(0));
    let handle = WindowManagerHandle {
        tx,
        event_rx,
        dropped_events: Arc::clone(&dropped_events),
    };
    let publisher = WindowEventPublisher {
        tx: event_tx,
        dropped_events,
    };
    (rx, handle, publisher)
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum WorkerCompletion {
    Running,
    Returned,
    SenderDisconnected,
}

impl WorkerCompletion {
    const fn is_finished(self) -> bool {
        !matches!(self, Self::Running)
    }
}

fn spawn_window_worker<F, T>(
    handle: WindowManagerHandle,
    worker: F,
) -> (JoinHandle<T>, CompletionReceiver<()>)
where
    F: FnOnce(WindowManagerHandle) -> T + Send + 'static,
    T: Send + 'static,
{
    let (completion_tx, completion_rx) = mpsc::channel();
    let worker_thread = std::thread::Builder::new()
        .name("neume-window-worker".into())
        .spawn(move || {
            let value = worker(handle);
            // This independent unbounded channel cannot be rejected because
            // the bounded request queue is full. If the worker panics before
            // reaching this point, dropping the sender is itself observable.
            let _ = completion_tx.send(());
            value
        })
        .expect("spawn neume-window-worker thread");
    (worker_thread, completion_rx)
}

/// Drain ready work, observe worker termination, then drain once more.
///
/// The completion receive synchronizes with everything the worker published
/// before returning. The second drain is therefore the fence that prevents a
/// request which raced the first drain from being abandoned at termination.
/// Sender disconnection is terminal too, because it means the worker unwound
/// before it could publish a normal completion signal.
fn drain_requests_and_observe_worker(
    rx: &Receiver<WindowRequest>,
    completion_rx: &CompletionReceiver<()>,
    mut handle_request: impl FnMut(WindowRequest),
) -> WorkerCompletion {
    while let Ok(request) = rx.try_recv() {
        handle_request(request);
    }
    let completion = match completion_rx.try_recv() {
        Ok(()) => WorkerCompletion::Returned,
        Err(CompletionTryRecvError::Empty) => WorkerCompletion::Running,
        Err(CompletionTryRecvError::Disconnected) => WorkerCompletion::SenderDisconnected,
    };
    if completion.is_finished() {
        while let Ok(request) = rx.try_recv() {
            handle_request(request);
        }
    }
    completion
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
    let (rx, handle, events) = channels(WINDOW_REQUEST_CAPACITY, WINDOW_MANAGER_EVENT_CAPACITY);
    #[cfg(target_os = "macos")]
    {
        macos::run(&rx, &handle, &events, worker)
    }
    #[cfg(not(target_os = "macos"))]
    {
        fallback::run(&rx, &handle, &events, worker)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    //! macOS-native window manager driving `NSApplication` plus a
    //! manual `CFRunLoopRunInMode` tick so plugin views receive
    //! AppKit events.

    use std::cell::Cell;
    use std::collections::HashMap;

    use crossbeam_channel::Receiver;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSWindow,
        NSWindowDelegate, NSWindowStyleMask,
    };
    use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
    use objc2_foundation::{
        MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
    };

    use super::{
        WindowDetach, WindowEventPublisher, WindowId, WindowManagerErrorDisposition,
        WindowManagerHandle, WindowRequest, WindowRequestDisposition, WindowRequestKind,
        drain_requests_and_observe_worker, spawn_window_worker,
    };
    use crate::plugin_host::PluginWindowHandle;

    struct ManagedWindow {
        window: Retained<NSWindow>,
        delegate: Retained<CloseDelegate>,
    }

    struct CloseDelegateState {
        id: WindowId,
        events: WindowEventPublisher,
        detach: WindowDetach,
        detached: Cell<bool>,
    }

    define_class!(
        // SAFETY: NSObject permits subclassing and this class has no Drop implementation.
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = CloseDelegateState]
        struct CloseDelegate;

        // SAFETY: NSObjectProtocol has no additional invariants.
        unsafe impl NSObjectProtocol for CloseDelegate {}

        // SAFETY: AppKit invokes the delegate on its main thread.
        unsafe impl NSWindowDelegate for CloseDelegate {
            #[unsafe(method(windowShouldClose:))]
            fn window_should_close(&self, _window: &NSWindow) -> bool {
                let state = self.ivars();
                let disposition = self.detach_editor();
                state
                    .events
                    .outcome(state.id, WindowRequestKind::Close, disposition);
                disposition == WindowRequestDisposition::Succeeded
            }
        }
    );

    impl CloseDelegate {
        fn new(
            mtm: MainThreadMarker,
            id: WindowId,
            events: WindowEventPublisher,
            detach: WindowDetach,
        ) -> Retained<Self> {
            let delegate = Self::alloc(mtm).set_ivars(CloseDelegateState {
                id,
                events,
                detach,
                detached: Cell::new(false),
            });
            // SAFETY: NSObject's designated initializer takes no arguments.
            unsafe { msg_send![super(delegate), init] }
        }

        fn detach_editor(&self) -> WindowRequestDisposition {
            let state = self.ivars();
            if !state.detached.get() && (state.detach)().is_err() {
                return WindowRequestDisposition::Failed(
                    WindowManagerErrorDisposition::DetachRejected,
                );
            }
            state.detached.set(true);
            WindowRequestDisposition::Succeeded
        }
    }

    pub(super) fn run<F, T>(
        rx: &Receiver<WindowRequest>,
        handle: &WindowManagerHandle,
        events: &WindowEventPublisher,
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

        let (worker_thread, completion_rx) = spawn_window_worker(handle.clone(), worker);

        let mut windows = HashMap::new();

        // Pump the CF run loop in short slices, then drain pending
        // requests. Each tick is 10 ms so plugin GUIs feel responsive
        // without burning a whole core when idle.
        loop {
            // Drive AppKit / Core Animation for ~10 ms. We pass
            // `returnAfterSourceHandled = true` so the loop returns
            // promptly once any source has fired.
            unsafe {
                let mode = kCFRunLoopDefaultMode;
                let _ = CFRunLoop::run_in_mode(mode, 0.01, true);
            }
            // AppKit has finished the close initiated by its title bar.
            windows.retain(|_, entry: &mut ManagedWindow| !entry.delegate.ivars().detached.get());

            // A completion signal never competes for bounded request capacity.
            // Once it is observed, the shared helper drains one final batch
            // before allowing this loop to terminate.
            let completion = drain_requests_and_observe_worker(rx, &completion_rx, |request| {
                handle_request(mtm, &mut windows, events, request);
            });
            if completion.is_finished() {
                break;
            }
        }

        // Close every still-open window before tearing down.
        for (_, entry) in windows.drain() {
            let _ = entry.delegate.detach_editor();
            entry.window.close();
        }

        worker_thread.join().expect("worker thread panicked")
    }

    fn handle_request(
        mtm: MainThreadMarker,
        windows: &mut HashMap<WindowId, ManagedWindow>,
        events: &WindowEventPublisher,
        request: WindowRequest,
    ) {
        match request {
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
                        Some(view) => Retained::as_ptr(&view)
                            .cast::<std::ffi::c_void>()
                            .cast_mut(),
                        None => std::ptr::null_mut(),
                    }
                };
                let handle = PluginWindowHandle::Cocoa(parent_view);
                let mut resize_parent = |(width, height): (u32, u32)| {
                    if width > 0 && height > 0 && (width, height) != size {
                        window.setContentSize(NSSize::new(f64::from(width), f64::from(height)));
                    }
                };
                if let Ok(detach) = on_attach(Some(handle), &mut resize_parent) {
                    let delegate = CloseDelegate::new(mtm, id, events.clone(), detach);
                    window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                    // Show and focus the window. AppKit starts delivering
                    // events into the plugin view from this point onward.
                    window.makeKeyAndOrderFront(None);
                    windows.insert(id, ManagedWindow { window, delegate });
                    events.outcome(
                        id,
                        WindowRequestKind::OpenForHost,
                        WindowRequestDisposition::Succeeded,
                    );
                } else {
                    window.close();
                    drop(window);
                    events.outcome(
                        id,
                        WindowRequestKind::OpenForHost,
                        WindowRequestDisposition::Failed(
                            WindowManagerErrorDisposition::AttachRejected,
                        ),
                    );
                }
            }
            WindowRequest::Close { id } => {
                let mut disposition = windows
                    .get(&id)
                    .map_or(WindowRequestDisposition::IgnoredUnknownWindow, |entry| {
                        entry.delegate.detach_editor()
                    });
                if disposition == WindowRequestDisposition::Succeeded {
                    disposition = close_parent(windows, id);
                }
                events.outcome(id, WindowRequestKind::Close, disposition);
            }
            WindowRequest::RetireHost { id, mut host } => {
                // A retired host is no longer reachable from its old runtime
                // slot. Release the actual owner before closing the parent.
                let disposition = if host.close_gui().is_ok() {
                    close_parent(windows, id)
                } else {
                    WindowRequestDisposition::Failed(WindowManagerErrorDisposition::DetachRejected)
                };
                host.deactivate();
                events.outcome(id, WindowRequestKind::Close, disposition);
            }
        }
    }

    fn close_parent(
        windows: &mut HashMap<WindowId, ManagedWindow>,
        id: WindowId,
    ) -> WindowRequestDisposition {
        if let Some(entry) = windows.remove(&id) {
            entry.window.close();
            WindowRequestDisposition::Succeeded
        } else {
            WindowRequestDisposition::IgnoredUnknownWindow
        }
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
        // The manager owns the retained window until the editor detaches.
        unsafe { window.setReleasedWhenClosed(false) };
        let ns_title = NSString::from_str(title);
        window.setTitle(&ns_title);
        window
    }
}

#[cfg(not(target_os = "macos"))]
mod fallback {
    //! Linux / Windows fallback. No platform run loop is available, so the
    //! manager emits a typed [`super::WindowManagerEvent`] failure for every
    //! `OpenForHost` request with no parent available to its callback. The
    //! per-platform follow-up briefs replace this with real X11 or Win32
    //! hosting.

    use crossbeam_channel::Receiver;

    use super::{
        WindowEventPublisher, WindowManagerErrorDisposition, WindowManagerHandle, WindowRequest,
        WindowRequestDisposition, WindowRequestKind, drain_requests_and_observe_worker,
        spawn_window_worker,
    };

    pub(super) fn run<F, T>(
        rx: &Receiver<WindowRequest>,
        handle: &WindowManagerHandle,
        events: &WindowEventPublisher,
        worker: F,
    ) -> T
    where
        F: FnOnce(WindowManagerHandle) -> T + Send + 'static,
        T: Send + 'static,
    {
        // The worker and completion signal use the same topology as macOS,
        // while request handling below remains a headless platform fallback.
        let (join, completion_rx) = spawn_window_worker(handle.clone(), worker);

        // Drain requests until the worker returns or panics. `OpenForHost` is
        // rejected through the same typed event stream as every other
        // lifecycle outcome. The shared helper performs a final request drain
        // after observing termination.
        loop {
            let completion = drain_requests_and_observe_worker(rx, &completion_rx, |request| {
                match request {
                    WindowRequest::OpenForHost { id, on_attach, .. } => {
                        // Give the caller a chance to clear its pending request.
                        let _ = on_attach(None, &mut |_| {});
                        events.outcome(
                            id,
                            WindowRequestKind::OpenForHost,
                            WindowRequestDisposition::Failed(
                                WindowManagerErrorDisposition::PlatformUnsupported,
                            ),
                        );
                    }
                    WindowRequest::Close { id } | WindowRequest::RetireHost { id, .. } => events
                        .outcome(
                            id,
                            WindowRequestKind::Close,
                            WindowRequestDisposition::IgnoredUnknownWindow,
                        ),
                }
            });
            if completion.is_finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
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
    fn event_stream_carries_success_identity_and_request_kind() {
        let (_request_rx, handle, events) = channels(1, 4);
        let id = WindowId::next();
        events.outcome(
            id,
            WindowRequestKind::OpenForHost,
            WindowRequestDisposition::Succeeded,
        );

        assert_eq!(
            handle.try_next_event(),
            Some(WindowManagerEvent::Outcome {
                id,
                request: WindowRequestKind::OpenForHost,
                disposition: WindowRequestDisposition::Succeeded,
            })
        );
        assert_eq!(handle.try_next_event(), None);
    }

    #[test]
    fn event_stream_carries_compact_failure_disposition() {
        let (_request_rx, handle, events) = channels(1, 4);
        let id = WindowId::next();
        events.outcome(
            id,
            WindowRequestKind::OpenForHost,
            WindowRequestDisposition::Failed(WindowManagerErrorDisposition::AttachRejected),
        );

        assert_eq!(
            handle.try_next_event(),
            Some(WindowManagerEvent::Outcome {
                id,
                request: WindowRequestKind::OpenForHost,
                disposition: WindowRequestDisposition::Failed(
                    WindowManagerErrorDisposition::AttachRejected,
                ),
            })
        );
    }

    #[test]
    fn event_overflow_is_visible_and_publication_recovers_after_drain() {
        let (_request_rx, handle, events) = channels(1, 1);
        let retained_id = WindowId::next();
        events.outcome(
            retained_id,
            WindowRequestKind::OpenForHost,
            WindowRequestDisposition::Succeeded,
        );
        events.outcome(
            WindowId::next(),
            WindowRequestKind::OpenForHost,
            WindowRequestDisposition::Failed(WindowManagerErrorDisposition::AttachRejected),
        );
        events.outcome(
            WindowId::next(),
            WindowRequestKind::Close,
            WindowRequestDisposition::IgnoredUnknownWindow,
        );

        assert_eq!(
            handle.try_next_event(),
            Some(WindowManagerEvent::Outcome {
                id: retained_id,
                request: WindowRequestKind::OpenForHost,
                disposition: WindowRequestDisposition::Succeeded,
            })
        );
        assert_eq!(
            handle.try_next_event(),
            Some(WindowManagerEvent::Overflow { dropped: 2 })
        );

        let resumed_id = WindowId::next();
        events.outcome(
            resumed_id,
            WindowRequestKind::Close,
            WindowRequestDisposition::IgnoredUnknownWindow,
        );
        assert_eq!(
            handle.try_next_event(),
            Some(WindowManagerEvent::Outcome {
                id: resumed_id,
                request: WindowRequestKind::Close,
                disposition: WindowRequestDisposition::IgnoredUnknownWindow,
            })
        );
        assert_eq!(handle.try_next_event(), None);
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
            other => {
                panic!("unexpected request: {other:?}")
            }
        }
    }

    #[test]
    fn handle_post_open_for_host_round_trips() {
        let (tx, rx) = bounded::<WindowRequest>(8);
        let handle = WindowManagerHandle::for_sender(tx);
        let id = WindowId::next();
        let cb: WindowAttach = Box::new(|_, _| Ok(Box::new(|| Ok(()))));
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
            let cb: WindowAttach = Box::new(|_, _| Ok(Box::new(|| Ok(()))));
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
                other => {
                    panic!("unexpected request: {other:?}")
                }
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
            other => {
                panic!("unexpected request: {other:?}")
            }
        }
        // Channel is now empty: the manager would simply consume and
        // ignore the unknown id.
        assert!(
            rx.try_recv().is_err(),
            "no spurious follow-up request must be generated"
        );
    }

    #[test]
    fn saturated_request_queue_drains_before_independent_completion_exits() {
        // Fill the entire bounded request queue before publishing completion.
        // Completion uses a separate unbounded channel, so it cannot be lost
        // behind these requests. The loop helper must process both requests in
        // FIFO order before it returns the terminal observation.
        let (tx, rx) = bounded::<WindowRequest>(2);
        let id_a = WindowId::next();
        let id_b = WindowId::next();
        tx.try_send(WindowRequest::Close { id: id_a }).unwrap();
        tx.try_send(WindowRequest::Close { id: id_b }).unwrap();
        assert!(tx.is_full());

        let (completion_tx, completion_rx) = std::sync::mpsc::channel();
        completion_tx.send(()).unwrap();
        let mut seen = Vec::new();
        let completion =
            drain_requests_and_observe_worker(&rx, &completion_rx, |request| match request {
                WindowRequest::Close { id } => seen.push(id),
                other => {
                    panic!("expected Close, got {other:?}")
                }
            });

        assert_eq!(completion, WorkerCompletion::Returned);
        assert_eq!(seen, vec![id_a, id_b]);
        assert!(rx.is_empty());
    }

    #[test]
    fn worker_panic_disconnects_completion_and_cannot_strand_manager_loop() {
        let (_request_rx, handle, _events) = channels(1, 1);
        let (worker, completion_rx) = spawn_window_worker(handle, |_handle| -> () {
            panic!("intentional worker panic");
        });

        // Joining first makes sender disconnection deterministic. The real
        // manager observes the same disconnection before joining and then
        // propagates this panic through its join result.
        assert!(worker.join().is_err());
        let (request_tx, request_rx) = bounded::<WindowRequest>(1);
        drop(request_tx);
        let completion =
            drain_requests_and_observe_worker(&request_rx, &completion_rx, |_| unreachable!());
        assert_eq!(completion, WorkerCompletion::SenderDisconnected);
    }

    /// Non-macOS fallback contract: posting an OpenForHost through the
    /// real fallback manager yields a typed unsupported outcome before
    /// the worker exits.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn non_macos_open_for_host_emits_platform_unsupported() {
        let v = run_main_thread(|handle| {
            let id = WindowId::next();
            let cb: WindowAttach = Box::new(|_, _| Ok(Box::new(|| Ok(()))));
            handle
                .post(WindowRequest::OpenForHost {
                    id,
                    title: "fallback".into(),
                    size: (320, 240),
                    on_attach: cb,
                })
                .expect("post succeeds");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
            let event = loop {
                if let Some(event) = handle.try_next_event() {
                    break event;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "fallback outcome did not arrive"
                );
                std::thread::yield_now();
            };
            (id, event)
        });
        assert_eq!(
            v.1,
            WindowManagerEvent::Outcome {
                id: v.0,
                request: WindowRequestKind::OpenForHost,
                disposition: WindowRequestDisposition::Failed(
                    WindowManagerErrorDisposition::PlatformUnsupported
                ),
            }
        );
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
