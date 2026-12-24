//! A minimal Win32 window host for plugin editors.
//!
//! CLAP's `win32` GUI API wants an `HWND` to parent into. The host creates the
//! window, gives the plugin its client area, and serves its messages on one
//! thread. All of this is user32 directly: no framework, and no crate to pull
//! in for a port that is one window and one message loop.
//!
//! Threading: create, show, resize and destroy a window on the thread that
//! runs [`run`]. Work for that thread is handed over with [`post`], which is
//! the Windows counterpart of the macOS `cocoa::on_main`; the loop wakes on an
//! event, so a posted job runs within microseconds and no timer poll is needed.
//! `OleInitialize` runs there too, because many plugin UIs use OLE for drag and
//! drop, and it must be the same thread that owns the windows.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Hcursor = *mut c_void;
type Hicon = *mut c_void;
type Hbrush = *mut c_void;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Hinstance,
    icon: Hicon,
    cursor: Hcursor,
    background: Hbrush,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    wparam: Wparam,
    lparam: Lparam,
    time: u32,
    pt: Point,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: *mut c_void,
        instance: Hinstance,
        param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn IsWindow(hwnd: Hwnd) -> i32;
    fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn AdjustWindowRectEx(rect: *mut Rect, style: u32, menu: i32, ex_style: u32) -> i32;
    fn MoveWindow(hwnd: Hwnd, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> Lresult;
    fn LoadCursorW(instance: Hinstance, name: *const u16) -> Hcursor;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn MsgWaitForMultipleObjectsEx(
        count: u32,
        handles: *const isize,
        timeout: u32,
        wake_mask: u32,
        flags: u32,
    ) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hinstance;
    fn CreateEventW(
        attributes: *mut c_void,
        manual_reset: i32,
        initial: i32,
        name: *const u16,
    ) -> isize;
    fn SetEvent(event: isize) -> i32;
    fn ResetEvent(event: isize) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> i32;
    fn OleUninitialize();
}

const WM_CLOSE: u32 = 0x0010;
const WM_DESTROY: u32 = 0x0002;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
/// No user resize grip: VST2 editors ask for their own new size through
/// audioMasterSizeWindow, and the host then resizes the client area to match.
/// A free frame drag would only leave dead space around the plugin's pixels.
const EDITOR_STYLE: u32 =
    (WS_OVERLAPPEDWINDOW & !WS_THICKFRAME & !WS_MAXIMIZEBOX) | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
const CW_USEDEFAULT: i32 = 0x8000_0000u32 as i32;
const SW_SHOW: i32 = 5;
const IDC_ARROW: usize = 32512;
const GWLP_USERDATA: i32 = -21;
const PM_REMOVE: u32 = 0x0001;
const QS_ALLINPUT: u32 = 0x04FF;
const MWMO_INPUTAVAILABLE: u32 = 0x0004;
const INFINITE: u32 = 0xFFFF_FFFF;
const WAIT_OBJECT_0: u32 = 0;
const CLASS_NAME: &str = "DarumaPluginEditor";

/// Windows that exist right now.
static OPEN: AtomicUsize = AtomicUsize::new(0);
static CLASS: OnceLock<Result<(), String>> = OnceLock::new();

/// Jobs waiting for the window thread. The macOS host posts to a run-loop
/// source; this is the same hand-off with an event instead of a run loop.
static JOBS: Mutex<Vec<Box<dyn FnOnce() + Send>>> = Mutex::new(Vec::new());
static WAKE: OnceLock<isize> = OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);

/// Repeating jobs on the editor thread, such as a plugin editor's idle tick.
/// A job is taken out while it runs so it may add or remove timers itself.
struct Timer {
    id: u64,
    /// HWND as an integer; zero means no owner. A timer whose window is gone
    /// is dropped before it runs again.
    owner: usize,
    interval: Duration,
    next: Instant,
    job: Option<Box<dyn FnMut() + Send>>,
}

static TIMERS: Mutex<Vec<Timer>> = Mutex::new(Vec::new());
static NEXT_TIMER: AtomicU64 = AtomicU64::new(1);

/// One editor window. The plugin is parented into its client area, and the
/// window is created, served and destroyed on one thread.
pub struct Window {
    hwnd: Hwnd,
    alive: Arc<AtomicBool>,
}

impl Window {
    /// Create a window whose client area is exactly `width` by `height`, which
    /// is the size the plugin asked for. The frame is added around it, so the
    /// plugin's drawing is never cropped by the title bar.
    pub fn open(title: &str, width: u32, height: u32) -> Result<Window, String> {
        register_class()?;
        let style = EDITOR_STYLE;
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: width.max(1) as i32,
            bottom: height.max(1) as i32,
        };
        let alive = Arc::new(AtomicBool::new(true));
        unsafe {
            if AdjustWindowRectEx(&mut rect, style, 0, 0) == 0 {
                return Err(crate::last_error());
            }
            let class = wide(CLASS_NAME);
            let title = wide(title);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance(),
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                return Err(format!("CreateWindowExW failed: {}", crate::last_error()));
            }
            // After creation, not in WM_NCCREATE: the window cannot be destroyed
            // before CreateWindowExW returns, so the pointer is always set in
            // time for WM_DESTROY.
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&alive) as isize);
            OPEN.fetch_add(1, Ordering::SeqCst);
            Ok(Window { hwnd, alive })
        }
    }

    /// The handle the plugin parents into (`clap_window.win32`).
    pub fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
            UpdateWindow(self.hwnd);
        }
    }

    /// The client area the plugin draws into, in pixels.
    pub fn client_size(&self) -> (u32, u32) {
        client_size_of(self.hwnd)
    }

    /// Resize the client area, keeping the window where it is on screen.
    pub fn set_client_size(&self, width: u32, height: u32) {
        set_client_size_of(self.hwnd, width, height);
    }

    /// True until the user closes the window or the host destroys it.
    pub fn is_open(&self) -> bool {
        self.alive.load(Ordering::SeqCst) && unsafe { IsWindow(self.hwnd) != 0 }
    }

    /// Destroy the window now.
    pub fn close(&self) {
        destroy(self.hwnd);
    }

    /// Give up ownership of the handle without destroying the window. The
    /// editor host keeps only the handle and closes it through `destroy`.
    ///
    /// This deliberately forgets the `alive` token: `WM_DESTROY` writes to it
    /// through the window's user data, so it has to outlive the window. That is
    /// one `Arc` (a pointer and a counter) per editor opened during the
    /// process, which is the price of not dangling inside a `WNDPROC`.
    pub fn into_raw(self) -> Hwnd {
        let hwnd = self.hwnd;
        std::mem::forget(self);
        hwnd
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.close();
    }
}

/// Serve posted jobs and window messages until [`stop`] is called. Call it on
/// the thread that creates the windows; the Windows sidecar calls this where
/// the macOS one calls `cocoa::run_main`.
pub fn run() {
    // OLE on the window thread: many plugin UIs register drop targets, and
    // drag and drop only works on an OLE-initialised thread. A failure here is
    // not fatal (RPC_E_CHANGED_MODE means something else initialised it).
    unsafe {
        let _ = OleInitialize(std::ptr::null_mut());
    }
    let wake = wake_handle();
    let mut msg: Msg = unsafe { std::mem::zeroed() };
    loop {
        drain_jobs();
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        run_timers();
        let timeout = timer_timeout_ms();
        if wake == 0 {
            // No event could be made: fall back to a short poll so a job or
            // timer still runs, at the cost of a millisecond or two.
            let poll = timeout.min(5);
            std::thread::sleep(Duration::from_millis(poll.max(1) as u64));
            continue;
        }
        let handles = [wake];
        let waited = unsafe {
            MsgWaitForMultipleObjectsEx(
                1,
                handles.as_ptr(),
                timeout,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
        if waited == WAIT_OBJECT_0 {
            unsafe {
                ResetEvent(wake);
            }
        } else if waited == WAIT_OBJECT_0 + 1 {
            while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
    unsafe { OleUninitialize() };
}

/// Hand a job to the window thread. It runs on the next turn of [`run`].
pub fn post(job: impl FnOnce() + Send + 'static) {
    let wake = wake_handle();
    match JOBS.lock() {
        Ok(mut jobs) => jobs.push(Box::new(job)),
        Err(poisoned) => poisoned.into_inner().push(Box::new(job)),
    }
    if wake != 0 {
        unsafe {
            SetEvent(wake);
        }
    }
}

/// Run `job` on the editor thread every `interval` until [`clear_timer`]. If
/// `owner` is a live window, the timer is dropped once that window is gone.
/// Returns the timer id.
pub fn set_interval(owner: Hwnd, interval: Duration, job: impl FnMut() + Send + 'static) -> u64 {
    let interval = interval.max(Duration::from_millis(1));
    let id = NEXT_TIMER.fetch_add(1, Ordering::Relaxed);
    let timer = Timer {
        id,
        owner: owner as usize,
        interval,
        next: Instant::now() + interval,
        job: Some(Box::new(job)),
    };
    match TIMERS.lock() {
        Ok(mut timers) => timers.push(timer),
        Err(poisoned) => poisoned.into_inner().push(timer),
    }
    let wake = wake_handle();
    if wake != 0 {
        unsafe {
            SetEvent(wake);
        }
    }
    id
}

/// Stop a timer made by [`set_interval`]. Safe to call from the timer's own
/// job; the job is dropped after it returns.
pub fn clear_timer(id: u64) {
    match TIMERS.lock() {
        Ok(mut timers) => timers.retain(|t| t.id != id),
        Err(poisoned) => poisoned.into_inner().retain(|t| t.id != id),
    }
    let wake = wake_handle();
    if wake != 0 {
        unsafe {
            SetEvent(wake);
        }
    }
}

/// Stop every timer owned by `owner`. The window close paths call this so a
/// dead editor never leaves a timer or a stale bookkeeping entry behind.
pub fn clear_timers_for(owner: Hwnd) {
    if owner.is_null() {
        return;
    }
    let removed = match TIMERS.lock() {
        Ok(mut timers) => {
            let before = timers.len();
            timers.retain(|t| t.owner != owner as usize);
            timers.len() != before
        }
        Err(poisoned) => {
            let mut timers = poisoned.into_inner();
            let before = timers.len();
            timers.retain(|t| t.owner != owner as usize);
            timers.len() != before
        }
    };
    if removed {
        let wake = wake_handle();
        if wake != 0 {
            unsafe {
                SetEvent(wake);
            }
        }
    }
}

/// Run every timer that is due now, one job at a time and without holding the
/// timer lock across the job.
fn run_timers() {
    loop {
        let due = {
            let mut timers = match TIMERS.lock() {
                Ok(timers) => timers,
                Err(poisoned) => poisoned.into_inner(),
            };
            timers.retain(|t| t.owner == 0 || is_alive(t.owner as Hwnd));
            let now = Instant::now();
            timers
                .iter_mut()
                .find(|t| t.job.is_some() && t.next <= now)
                .and_then(|t| t.job.take().map(|job| (t.id, t.interval, job)))
        };
        let Some((id, interval, mut job)) = due else {
            break;
        };
        job();
        let mut timers = match TIMERS.lock() {
            Ok(timers) => timers,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(timer) = timers.iter_mut().find(|t| t.id == id && t.job.is_none()) {
            timer.job = Some(job);
            timer.next = Instant::now() + interval;
        }
    }
}

/// How long the loop may sleep before the next timer is due, or INFINITE when
/// no timer is registered.
fn timer_timeout_ms() -> u32 {
    let timers = match TIMERS.lock() {
        Ok(timers) => timers,
        Err(poisoned) => poisoned.into_inner(),
    };
    let now = Instant::now();
    let Some(next) = timers
        .iter()
        .filter(|t| t.job.is_some())
        .map(|t| t.next.saturating_duration_since(now))
        .min()
    else {
        return INFINITE;
    };
    let ms = (next.as_micros() + 999) / 1000;
    ms.clamp(1, (INFINITE as u128) - 1) as u32
}

/// End [`run`].
pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
    let wake = wake_handle();
    if wake != 0 {
        unsafe {
            SetEvent(wake);
        }
    }
}

/// How many editor windows are open.
pub fn open_windows() -> usize {
    OPEN.load(Ordering::SeqCst)
}

/// True when this handle still names a live editor window. The flag is cleared
/// in `WM_DESTROY`, so a recycled handle value cannot read as open.
pub fn is_alive(hwnd: Hwnd) -> bool {
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        if IsWindow(hwnd) == 0 {
            return false;
        }
        let alive = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AtomicBool;
        if alive.is_null() {
            return false;
        }
        (*alive).load(Ordering::SeqCst)
    }
}

/// Destroy one window, if it is still there.
pub fn destroy(hwnd: Hwnd) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
    }
}

pub fn client_size_of(hwnd: Hwnd) -> (u32, u32) {
    let mut rect = Rect::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    (
        (rect.right - rect.left).max(0) as u32,
        (rect.bottom - rect.top).max(0) as u32,
    )
}

pub fn set_client_size_of(hwnd: Hwnd, width: u32, height: u32) {
    let mut rect = Rect {
        left: 0,
        top: 0,
        right: width.max(1) as i32,
        bottom: height.max(1) as i32,
    };
    let mut frame = Rect::default();
    unsafe {
        if AdjustWindowRectEx(&mut rect, EDITOR_STYLE, 0, 0) == 0 {
            return;
        }
        GetWindowRect(hwnd, &mut frame);
        MoveWindow(
            hwnd,
            frame.left,
            frame.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            1,
        );
    }
}

/// The event the loop waits on. Created once, on first use.
fn wake_handle() -> isize {
    *WAKE.get_or_init(|| unsafe { CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null()) })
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

unsafe extern "system" fn wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    wparam: Wparam,
    lparam: Lparam,
) -> Lresult {
    match msg {
        // The red button asks to close one editor. The window is only hidden
        // here: the plugin's GUI lives inside it, and destroying the frame
        // first would take the plugin's child window with it, leaving the host
        // to call `gui.destroy` on a window that no longer exists. Marking the
        // window closed lets the host detach the GUI and then destroy the
        // handle, in that order.
        WM_CLOSE => {
            let alive = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AtomicBool;
            if !alive.is_null() {
                (*alive).store(false, Ordering::SeqCst);
            }
            ShowWindow(hwnd, 0); // SW_HIDE
            0
        }
        WM_DESTROY => {
            let alive = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AtomicBool;
            if !alive.is_null() {
                (*alive).store(false, Ordering::SeqCst);
            }
            OPEN.fetch_sub(1, Ordering::SeqCst);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn register_class() -> Result<(), String> {
    // The result is cached, not just the attempt: a second window after a
    // failed registration must report the same refusal, not a false success.
    CLASS
        .get_or_init(|| {
            let class_name = wide(CLASS_NAME);
            let class = WndClassW {
                style: 0,
                wnd_proc: Some(wnd_proc),
                cls_extra: 0,
                wnd_extra: 0,
                instance: instance(),
                icon: std::ptr::null_mut(),
                cursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW as *const u16) },
                // The plugin paints the whole client area; a background brush
                // would only flash the wrong colour behind it.
                background: std::ptr::null_mut(),
                menu_name: std::ptr::null(),
                class_name: class_name.as_ptr(),
            };
            let atom = unsafe { RegisterClassW(&class) };
            if atom == 0 {
                Err(format!("RegisterClassW failed: {}", crate::last_error()))
            } else {
                Ok(())
            }
        })
        .clone()
}

/// This process's module handle. The sidecar is one executable, so it is also
/// the instance that owns the window class.
fn instance() -> Hinstance {
    unsafe { GetModuleHandleW(std::ptr::null()) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_needs_a_thread_and_is_tracked_while_open() {
        // Creating a window on a test thread is valid Win32: the window is owned
        // by that thread, and `run` serves it there.
        let window = Window::open("Daruma editor test", 320, 200).expect("a window opens");
        assert_eq!(open_windows(), 1);
        assert!(window.is_open());
        let (w, h) = window.client_size();
        assert_eq!((w, h), (320, 200), "the client area is what the plugin asked for");
        window.set_client_size(400, 240);
        assert_eq!(window.client_size(), (400, 240));
        let hwnd = window.hwnd();
        assert!(is_alive(hwnd));
        window.close();
        assert!(!window.is_open());
        assert!(!is_alive(hwnd), "a destroyed window reads as closed");
        assert_eq!(open_windows(), 0, "a closed window is no longer counted");
    }

    #[test]
    fn a_posted_job_changes_its_captures_on_the_loop_thread() {
        // The loop has to be running; this checks the queue itself, which is the
        // part a non-Windows machine cannot exercise.
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = flag.clone();
        post(move || seen.store(true, std::sync::atomic::Ordering::SeqCst));
        // `run` would consume it; here the loop is not running, so drain it the
        // way the loop does.
        drain_jobs();
        assert!(flag.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn an_interval_timer_registers_and_clears() {
        let owner = 0x1234 as Hwnd;
        let id = set_interval(owner, Duration::from_millis(25), || {});
        assert_ne!(id, 0);
        assert!(TIMERS
            .lock()
            .map(|timers| timers.iter().any(|t| t.id == id))
            .unwrap_or(false));
        clear_timers_for(owner);
        assert!(!TIMERS
            .lock()
            .map(|timers| timers.iter().any(|t| t.id == id))
            .unwrap_or(true));
        // A null owner is never a valid window key; clearing it does nothing.
        let id = set_interval(std::ptr::null_mut(), Duration::from_millis(25), || {});
        clear_timers_for(std::ptr::null_mut());
        assert!(TIMERS
            .lock()
            .map(|timers| timers.iter().any(|t| t.id == id))
            .unwrap_or(false));
        clear_timer(id);
    }

    #[test]
    fn a_due_timer_runs_and_can_clear_itself() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let slot = Arc::new(AtomicU64::new(0));
        let slot_for_job = slot.clone();
        let id = set_interval(std::ptr::null_mut(), Duration::from_millis(1), move || {
            seen.fetch_add(1, Ordering::SeqCst);
            clear_timer(slot_for_job.load(Ordering::SeqCst));
        });
        slot.store(id, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(10));
        run_timers();
        assert!(calls.load(Ordering::SeqCst) >= 1, "the due timer must run");
        assert!(!TIMERS
            .lock()
            .map(|timers| timers.iter().any(|t| t.id == id))
            .unwrap_or(true));
    }

    #[test]
    fn a_timer_for_a_dead_window_is_dropped_unrun() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let id = set_interval(0x4321 as Hwnd, Duration::from_millis(1), move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(10));
        run_timers();
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert!(!TIMERS
            .lock()
            .map(|timers| timers.iter().any(|t| t.id == id))
            .unwrap_or(true));
    }
}
