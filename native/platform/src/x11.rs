//! A minimal X11 window host for plugin editors.
//!
//! CLAP's Linux GUI API is `x11`; its `clap_window` member is just the host
//! window id, and the plugin opens its own display. The host creates one
//! top-level window per editor, gives the plugin that id as its parent, and
//! serves the windows on the thread that runs [`run`]. On Wayland this runs
//! through XWayland, which is how Linux plugin editors are normally embedded.
//!
//! The loop is deliberately small: Xlib, a job queue and a 5 ms poll. The queue
//! is the same hand-off macOS gets from `cocoa::on_main` and Windows gets from
//! `win32::post`; plugin GUI calls stay on the one thread that owns the display.

#![allow(non_snake_case)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

type Display = c_void;
pub type WindowId = c_ulong;
type Atom = c_ulong;

const CLIENT_MESSAGE: c_int = 33;
const DESTROY_NOTIFY: c_int = 17;
const STRUCTURE_NOTIFY_MASK: c_long = 1 << 17;
const EXPOSURE_MASK: c_long = 1 << 15;
/// Xutil.h: the hints say the frame has a fixed minimum and maximum size.
const PMIN_SIZE: c_long = 1 << 4;
const PMAX_SIZE: c_long = 1 << 5;

/// XEvent is a union of every event structure; 192 bytes is its size on the
/// 64-bit Linux targets Daruma ships. The event type is always the first int.
#[repr(C, align(8))]
struct XEvent {
    data: [u8; 192],
}

impl XEvent {
    fn zeroed() -> Self {
        Self { data: [0; 192] }
    }

    fn type_(&self) -> c_int {
        unsafe { (self.data.as_ptr() as *const c_int).read_unaligned() }
    }
}

#[repr(C)]
struct XDestroyWindowEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut Display,
    event: WindowId,
    window: WindowId,
}

#[repr(C)]
struct XAspect {
    x: c_int,
    y: c_int,
}

/// Xutil.h's XSizeHints. Only min/max size are used, but the full struct keeps
/// the fields the server writes at their real offsets.
#[repr(C)]
struct XSizeHints {
    flags: c_long,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    min_width: c_int,
    min_height: c_int,
    max_width: c_int,
    max_height: c_int,
    width_inc: c_int,
    height_inc: c_int,
    min_aspect: XAspect,
    max_aspect: XAspect,
    base_width: c_int,
    base_height: c_int,
    win_gravity: c_int,
}

#[repr(C)]
struct XClientMessageEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut Display,
    window: WindowId,
    message_type: Atom,
    format: c_int,
    data: [c_long; 5],
}

#[link(name = "X11")]
extern "C" {
    fn XInitThreads() -> c_int;
    fn XOpenDisplay(name: *const c_char) -> *mut Display;
    fn XCloseDisplay(display: *mut Display) -> c_int;
    fn XDefaultScreen(display: *mut Display) -> c_int;
    fn XRootWindow(display: *mut Display, screen: c_int) -> WindowId;
    fn XCreateSimpleWindow(
        display: *mut Display,
        parent: WindowId,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> WindowId;
    fn XDestroyWindow(display: *mut Display, window: WindowId) -> c_int;
    fn XSelectInput(display: *mut Display, window: WindowId, mask: c_long) -> c_int;
    fn XMapWindow(display: *mut Display, window: WindowId) -> c_int;
    fn XUnmapWindow(display: *mut Display, window: WindowId) -> c_int;
    fn XResizeWindow(
        display: *mut Display,
        window: WindowId,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XStoreName(display: *mut Display, window: WindowId, name: *const c_char) -> c_int;
    fn XSetWMProtocols(
        display: *mut Display,
        window: WindowId,
        protocols: *const Atom,
        count: c_int,
    ) -> c_int;
    fn XInternAtom(display: *mut Display, name: *const c_char, only_if_exists: c_int) -> Atom;
    fn XGetGeometry(
        display: *mut Display,
        drawable: WindowId,
        root: *mut WindowId,
        x: *mut c_int,
        y: *mut c_int,
        width: *mut c_uint,
        height: *mut c_uint,
        border_width: *mut c_uint,
        depth: *mut c_uint,
    ) -> c_int;
    fn XSetWMNormalHints(
        display: *mut Display,
        window: WindowId,
        hints: *const XSizeHints,
    ) -> c_int;
    #[cfg(test)]
    fn XSendEvent(
        display: *mut Display,
        window: WindowId,
        propagate: c_int,
        event_mask: c_long,
        event: *mut XEvent,
    ) -> c_int;
    fn XPending(display: *mut Display) -> c_int;
    fn XNextEvent(display: *mut Display, event: *mut XEvent) -> c_int;
    fn XFlush(display: *mut Display) -> c_int;
}

static STOP: AtomicBool = AtomicBool::new(false);
static JOBS: Mutex<Vec<Box<dyn FnOnce() + Send>>> = Mutex::new(Vec::new());
static OPEN: OnceLock<Mutex<HashMap<WindowId, Arc<AtomicBool>>>> = OnceLock::new();

fn open_windows() -> &'static Mutex<HashMap<WindowId, Arc<AtomicBool>>> {
    OPEN.get_or_init(|| Mutex::new(HashMap::new()))
}

struct Ctx {
    display: *mut Display,
    wm_delete: Atom,
}

thread_local! {
    /// Set by `run` and read only on that same thread. Window creation, events
    /// and destruction all happen there, so Xlib is never called cross-thread.
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

/// One top-level editor window. The plugin draws into a child of this window.
pub struct Window {
    xid: WindowId,
    alive: Arc<AtomicBool>,
}

// The handle is an XID, not a pointer. No thread except the X11 thread calls
// Xlib on it, and the liveness token is atomic.
unsafe impl Send for Window {}

impl Window {
    /// Create a hidden window. The plugin is attached before `show`, so the
    /// user never sees an empty frame.
    pub fn open(title: &str, width: u32, height: u32) -> Result<Window, String> {
        Self::open_with_alive(title, width, height, Arc::new(AtomicBool::new(true)))
    }

    /// Same as `open`, with the liveness token the editor host already holds.
    pub fn open_with_alive(
        title: &str,
        width: u32,
        height: u32,
        alive: Arc<AtomicBool>,
    ) -> Result<Window, String> {
        let title = CString::new(title).map_err(|e| e.to_string())?;
        let xid = CTX.with(|cell| {
            let borrowed = cell.borrow();
            let Some(ctx) = borrowed.as_ref() else {
                return Err(no_display());
            };
            let display = ctx.display;
            unsafe {
                let screen = XDefaultScreen(display);
                let root = XRootWindow(display, screen);
                let xid = XCreateSimpleWindow(
                    display,
                    root,
                    80,
                    80,
                    width.max(1),
                    height.max(1),
                    0,
                    0,
                    0,
                );
                if xid == 0 {
                    return Err("XCreateSimpleWindow returned 0".to_string());
                }
                XSelectInput(display, xid, STRUCTURE_NOTIFY_MASK | EXPOSURE_MASK);
                XStoreName(display, xid, title.as_ptr());
                let protocols = [ctx.wm_delete];
                XSetWMProtocols(display, xid, protocols.as_ptr(), 1);
                set_size_hints(display, xid, width.max(1), height.max(1));
                XFlush(display);
                Ok(xid)
            }
        })?;
        if let Ok(mut windows) = open_windows().lock() {
            windows.insert(xid, alive.clone());
        }
        Ok(Window { xid, alive })
    }

    /// The XID cast to the opaque handle the editor host stores.
    pub fn id(&self) -> *mut c_void {
        self.xid as *mut c_void
    }

    /// Show the frame after the plugin's child window is in place.
    pub fn show(&self) {
        CTX.with(|cell| {
            if let Some(ctx) = cell.borrow().as_ref() {
                unsafe {
                    XMapWindow(ctx.display, self.xid);
                    XFlush(ctx.display);
                }
            }
        });
    }

    /// Set the top-level size to the plugin's requested client size.
    pub fn set_client_size(&self, width: u32, height: u32) {
        CTX.with(|cell| {
            if let Some(ctx) = cell.borrow().as_ref() {
                unsafe {
                    XResizeWindow(ctx.display, self.xid, width.max(1), height.max(1));
                    set_size_hints(ctx.display, self.xid, width.max(1), height.max(1));
                    XFlush(ctx.display);
                }
            }
        });
    }

    /// The plugin's drawing area, as the window server reports it.
    pub fn client_size(&self) -> (u32, u32) {
        CTX.with(|cell| {
            let borrowed = cell.borrow();
            let Some(ctx) = borrowed.as_ref() else {
                return (0, 0);
            };
            unsafe {
                let mut root = 0;
                let mut x = 0;
                let mut y = 0;
                let mut width: c_uint = 0;
                let mut height: c_uint = 0;
                let mut border: c_uint = 0;
                let mut depth: c_uint = 0;
                if XGetGeometry(
                    ctx.display,
                    self.xid,
                    &mut root,
                    &mut x,
                    &mut y,
                    &mut width,
                    &mut height,
                    &mut border,
                    &mut depth,
                ) == 0
                {
                    return (0, 0);
                }
                (width, height)
            }
        })
    }

    /// True until the user closes the frame or the host destroys it.
    pub fn is_open(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
            && open_windows()
                .lock()
                .map(|w| w.contains_key(&self.xid))
                .unwrap_or(false)
    }

    /// Give up ownership of the XID without destroying the window.
    pub fn into_raw(self) -> *mut c_void {
        let xid = self.xid;
        std::mem::forget(self);
        xid as *mut c_void
    }

    /// Destroy the window now.
    pub fn close(&self) {
        destroy(self.xid as *mut c_void);
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.close();
    }
}

/// Serve X11 events and posted jobs until [`stop`] is called. Run it on the
/// process's main thread; that is the thread CLAP calls "main" for GUI work.
pub fn run() {
    STOP.store(false, Ordering::SeqCst);
    unsafe {
        XInitThreads();
    }
    let display = unsafe { XOpenDisplay(std::ptr::null()) };
    if display.is_null() {
        eprintln!(
            "[edo-host] no X display; plugin editor windows need X11 or XWayland (DISPLAY is not set)"
        );
        // Keep the host alive: audio still works, and the app can use the
        // parameter sheet. Editor requests fail with a clear message.
        while !STOP.load(Ordering::SeqCst) {
            drain_jobs();
            std::thread::sleep(Duration::from_millis(10));
        }
        return;
    }
    let wm_protocols =
        unsafe { XInternAtom(display, b"WM_PROTOCOLS\0".as_ptr() as *const c_char, 0) };
    let wm_delete =
        unsafe { XInternAtom(display, b"WM_DELETE_WINDOW\0".as_ptr() as *const c_char, 0) };
    let ctx = Ctx { display, wm_delete };
    CTX.with(|cell| *cell.borrow_mut() = Some(ctx));

    while !STOP.load(Ordering::SeqCst) {
        while unsafe { XPending(display) } > 0 {
            let mut event = XEvent::zeroed();
            unsafe {
                XNextEvent(display, &mut event);
            }
            handle_event(display, wm_protocols, wm_delete, &event);
        }
        drain_jobs();
        std::thread::sleep(Duration::from_millis(5));
    }

    // The process is leaving; drop any frames still mapped. The plugin views
    // are detached by the IPC shutdown path before this runs in the normal
    // case, and the process is about to end in every case.
    let remaining: Vec<WindowId> = open_windows()
        .lock()
        .map(|mut windows| windows.drain().map(|(id, _)| id).collect())
        .unwrap_or_default();
    for xid in remaining {
        unsafe {
            XDestroyWindow(display, xid);
        }
    }
    unsafe {
        XFlush(display);
        XCloseDisplay(display);
    }
    CTX.with(|cell| *cell.borrow_mut() = None);
}

fn handle_event(display: *mut Display, wm_protocols: Atom, wm_delete: Atom, event: &XEvent) {
    match event.type_() {
        DESTROY_NOTIFY => {
            let e = unsafe { &*(event as *const XEvent as *const XDestroyWindowEvent) };
            if let Ok(mut windows) = open_windows().lock() {
                if let Some(alive) = windows.remove(&e.window) {
                    alive.store(false, Ordering::SeqCst);
                }
            }
        }
        CLIENT_MESSAGE => {
            let e = unsafe { &*(event as *const XEvent as *const XClientMessageEvent) };
            // WM_DELETE_WINDOW is a protocol, so the event's message_type is
            // WM_PROTOCOLS and the delete atom is data[0]. Comparing the type
            // directly to WM_DELETE_WINDOW makes every window-manager close a
            // no-op.
            if e.message_type != wm_protocols || e.format != 32 {
                return;
            }
            let is_delete = e.data[0] as Atom == wm_delete;
            if !is_delete {
                return;
            }
            if let Ok(windows) = open_windows().lock() {
                if let Some(alive) = windows.get(&e.window) {
                    alive.store(false, Ordering::SeqCst);
                }
            }
            // Hide now; the host detaches the plugin's GUI and then destroys
            // the frame. Destroying it here would take the plugin's child
            // window before `gui.destroy` runs.
            unsafe {
                XUnmapWindow(display, e.window);
                XFlush(display);
            }
        }
        _ => {}
    }
}

/// End [`run`].
pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Hand a job to the X11 thread and wait for its result.
pub fn on_main<T, F>(f: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    post(move || {
        let _ = tx.send(f());
    });
    rx.recv()
        .expect("the X11 thread stopped before the job ran")
}

/// Hand a job to the X11 thread without waiting.
pub fn on_main_async<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    post(f);
}

fn post(job: impl FnOnce() + Send + 'static) {
    match JOBS.lock() {
        Ok(mut jobs) => jobs.push(Box::new(job)),
        Err(poisoned) => poisoned.into_inner().push(Box::new(job)),
    }
}

fn drain_jobs() {
    let jobs: Vec<Box<dyn FnOnce() + Send>> = match JOBS.lock() {
        Ok(mut jobs) => jobs.drain(..).collect(),
        Err(poisoned) => poisoned.into_inner().drain(..).collect(),
    };
    for job in jobs {
        job();
    }
}

/// True while this XID is a live editor window. The flag is cleared by
/// `WM_DELETE_WINDOW` and `DestroyNotify`, not by polling the server.
pub fn is_alive(window: *mut c_void) -> bool {
    if window.is_null() {
        return false;
    }
    open_windows()
        .lock()
        .ok()
        .and_then(|windows| windows.get(&(window as WindowId)).cloned())
        .map(|alive| alive.load(Ordering::SeqCst))
        .unwrap_or(false)
}

/// Destroy one window, on the X11 thread.
fn set_size_hints(display: *mut Display, window: WindowId, width: u32, height: u32) {
    let hints = XSizeHints {
        flags: PMIN_SIZE | PMAX_SIZE,
        x: 0,
        y: 0,
        width: width as c_int,
        height: height as c_int,
        min_width: width as c_int,
        min_height: height as c_int,
        max_width: width as c_int,
        max_height: height as c_int,
        width_inc: 0,
        height_inc: 0,
        min_aspect: XAspect { x: 0, y: 0 },
        max_aspect: XAspect { x: 0, y: 0 },
        base_width: 0,
        base_height: 0,
        win_gravity: 0,
    };
    unsafe {
        XSetWMNormalHints(display, window, &hints);
    }
}

pub fn destroy(window: *mut c_void) {
    if window.is_null() {
        return;
    }
    let xid = window as WindowId;
    let known = open_windows()
        .lock()
        .map(|mut windows| windows.remove(&xid).is_some())
        .unwrap_or(false);
    if !known {
        return;
    }
    CTX.with(|cell| {
        if let Some(ctx) = cell.borrow().as_ref() {
            unsafe {
                XDestroyWindow(ctx.display, xid);
                XFlush(ctx.display);
            }
        }
    });
}

pub fn client_size_of(window: *mut c_void) -> (u32, u32) {
    if window.is_null() {
        return (0, 0);
    }
    CTX.with(|cell| {
        let borrowed = cell.borrow();
        let Some(ctx) = borrowed.as_ref() else {
            return (0, 0);
        };
        unsafe {
            let mut root = 0;
            let mut x = 0;
            let mut y = 0;
            let mut width: c_uint = 0;
            let mut height: c_uint = 0;
            let mut border: c_uint = 0;
            let mut depth: c_uint = 0;
            if XGetGeometry(
                ctx.display,
                window as WindowId,
                &mut root,
                &mut x,
                &mut y,
                &mut width,
                &mut height,
                &mut border,
                &mut depth,
            ) == 0
            {
                return (0, 0);
            }
            (width, height)
        }
    })
}

/// A short description for the host log.
pub fn report(window: *mut c_void) -> String {
    if !is_alive(window) {
        return "no window".into();
    }
    let (w, h) = client_size_of(window);
    format!("x11 window 0x{:x}, client {w}x{h}", window as usize)
}

/// How many editor windows are open.
pub fn open_windows_count() -> usize {
    open_windows().lock().map(|w| w.len()).unwrap_or(0)
}

fn no_display() -> String {
    "no X11 display: plugin editor windows need X11 or XWayland (DISPLAY is not set)".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_resizes_and_closes_on_the_x11_thread() {
        if std::env::var_os("DISPLAY").is_none() {
            eprintln!("skipped: DISPLAY is not set");
            return;
        }
        let loop_thread = std::thread::spawn(run);
        let window =
            on_main(|| Window::open("Daruma editor test", 320, 200)).expect("an X11 window opens");
        window.show();
        let raw = window.into_raw() as usize;
        let (size, alive) = on_main(move || {
            let handle = raw as *mut c_void;
            (client_size_of(handle), is_alive(handle))
        });
        assert_eq!(size, (320, 200));
        assert!(alive, "a mapped window is alive");
        let size = on_main(move || {
            let handle = raw as *mut c_void;
            // Resize through the same helper the editor uses.
            CTX.with(|cell| {
                if let Some(ctx) = cell.borrow().as_ref() {
                    unsafe {
                        XResizeWindow(ctx.display, raw as WindowId, 400, 240);
                        set_size_hints(ctx.display, raw as WindowId, 400, 240);
                        XFlush(ctx.display);
                    }
                }
            });
            client_size_of(handle)
        });
        assert_eq!(size, (400, 240));

        // A real window-manager close: message_type is WM_PROTOCOLS and
        // data[0] is WM_DELETE_WINDOW. The host must mark the frame closed.
        let sent = on_main(move || {
            CTX.with(|cell| {
                let ctx = cell.borrow();
                let ctx = ctx.as_ref().expect("the display context");
                let mut event = XEvent::zeroed();
                unsafe {
                    let e = &mut *(&mut event as *mut XEvent as *mut XClientMessageEvent);
                    e.type_ = CLIENT_MESSAGE;
                    e.send_event = 1;
                    e.display = ctx.display;
                    e.window = raw as WindowId;
                    e.message_type =
                        XInternAtom(ctx.display, b"WM_PROTOCOLS\0".as_ptr() as *const c_char, 0);
                    e.format = 32;
                    e.data[0] = ctx.wm_delete as c_long;
                    XSendEvent(ctx.display, raw as WindowId, 0, 0, &mut event)
                }
            })
        });
        assert_ne!(sent, 0, "XSendEvent accepted the close message");
        std::thread::sleep(Duration::from_millis(30));
        assert!(
            !is_alive(raw as *mut c_void),
            "WM_DELETE_WINDOW marks the frame closed"
        );
        on_main(move || destroy(raw as *mut c_void));
        assert!(!is_alive(raw as *mut c_void));
        stop();
        let _ = loop_thread.join();
    }
}
