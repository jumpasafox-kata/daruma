//! Just enough Objective-C to host plugin editors in real macOS windows.
//!
//! Declared by hand like the rest of the FFI here: `objc_msgSend` is called
//! through a transmuted function pointer with the signature the selector needs.
//! On Intel a struct return larger than two eightbytes (an `NSRect`) goes
//! through `objc_msgSend_stret` and a hidden result pointer instead; `rect`
//! picks the right entry point. Apple silicon has one `objc_msgSend`.
//!
//! Threading: the process's main thread belongs to AppKit and sits inside
//! `run_main` for the life of the process, so windows get a real event loop
//! instead of being drained by hand. Every other function here must be called
//! on that thread; work is handed over with `on_main` / `on_main_async`, which
//! post it to a run-loop source in the main loop.

#![allow(non_snake_case, dead_code)]

use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Mutex, Once};

pub type Id = *mut c_void;
type Sel = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

impl CGRect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            origin: CGPoint { x, y },
            size: CGSize {
                width: w,
                height: h,
            },
        }
    }
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
    /// The Intel return path for a struct larger than two eightbytes (an
    /// `NSRect`/`CGRect` is four). Apple silicon has no such entry point: one
    /// `objc_msgSend` handles every return shape there.
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
    fn object_getClassName(obj: Id) -> *const c_char;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {
    /// Look up a class by name (rather than four-character code): Audio Unit
    /// editor bundles register their view class only once they are loaded.
    fn NSClassFromString(name: Id) -> Id;
}

// A run-loop source in the main loop is the hand-off point: CoreFoundation is
// already linked, and unlike libdispatch it needs no extra framework.
type CFRunLoopRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFStringRef = *mut c_void;
type CFAllocatorRef = *mut c_void;

#[repr(C)]
struct CFRunLoopSourceContext {
    version: isize,
    info: *mut c_void,
    retain: Option<extern "C" fn(*const c_void) -> *const c_void>,
    release: Option<extern "C" fn(*const c_void)>,
    copy_description: Option<extern "C" fn(*const c_void) -> CFStringRef>,
    equal: Option<extern "C" fn(*const c_void, *const c_void) -> u8>,
    hash: Option<extern "C" fn(*const c_void) -> usize>,
    schedule: Option<extern "C" fn(*mut c_void, CFRunLoopRef, CFStringRef)>,
    cancel: Option<extern "C" fn(*mut c_void, CFRunLoopRef, CFStringRef)>,
    perform: Option<extern "C" fn(*mut c_void)>,
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRunLoopGetMain() -> CFRunLoopRef;
    fn CFRunLoopWakeUp(rl: CFRunLoopRef);
    fn CFRunLoopSourceCreate(
        alloc: CFAllocatorRef,
        order: isize,
        context: *const CFRunLoopSourceContext,
    ) -> CFRunLoopSourceRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopSourceSignal(source: CFRunLoopSourceRef);
    static kCFRunLoopCommonModes: CFStringRef;
}

/// One ObjC message: `send!(signature, receiver, "selector:" [, args…])`.
macro_rules! send {
    ($sig:ty, $obj:expr, $name:expr $(, $arg:expr)*) => {{
        let p = objc_msgSend as *const c_void;
        let f: $sig = unsafe { std::mem::transmute_copy(&p) };
        let _ = $obj;
        unsafe { f($obj, sel($name) $(, $arg)*) }
    }};
}

/// A message whose method returns an `NSRect`/`CGRect`. On Intel that is larger
/// than two eightbytes, so the ABI calls for `objc_msgSend_stret` and a hidden
/// result pointer; sending it through plain `objc_msgSend` makes the callee
/// write through a pointer it was never given, which crashes on the first
/// `frame` or `bounds` a plugin view answers.
fn rect(obj: Id, name: &str) -> CGRect {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let p = objc_msgSend_stret as *const c_void;
        let f: unsafe extern "C" fn(*mut CGRect, Id, Sel) = std::mem::transmute_copy(&p);
        let mut r = CGRect::default();
        f(&mut r, obj, sel(name));
        r
    }
    #[cfg(not(target_arch = "x86_64"))]
    unsafe {
        let p = objc_msgSend as *const c_void;
        let f: unsafe extern "C" fn(Id, Sel) -> CGRect = std::mem::transmute_copy(&p);
        f(obj, sel(name))
    }
}

fn sel(name: &str) -> Sel {
    let c = CString::new(name).unwrap_or_default();
    unsafe { sel_registerName(c.as_ptr()) }
}

fn cls(name: &str) -> Id {
    let c = CString::new(name).unwrap_or_default();
    unsafe { objc_getClass(c.as_ptr()) }
}

pub fn nsstring(text: &str) -> Id {
    let c = CString::new(text).unwrap_or_default();
    send!(
        unsafe extern "C" fn(Id, Sel, *const c_char) -> Id,
        cls("NSString"),
        "stringWithUTF8String:",
        c.as_ptr()
    )
}

fn shared_app() -> Id {
    send!(
        unsafe extern "C" fn(Id, Sel) -> Id,
        cls("NSApplication"),
        "sharedApplication"
    )
}

/* ------------------------------------------------------------- threading */

type Job = Box<dyn FnOnce() + Send + 'static>;

/// Work waiting for the AppKit thread.
static JOBS: Mutex<Vec<Job>> = Mutex::new(Vec::new());
/// The source in the main loop that drains `JOBS`.
static SOURCE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static APP_READY: AtomicBool = AtomicBool::new(false);

extern "C" fn run_jobs(_info: *mut c_void) {
    // Swap the queue out first: a job that posts more work must not deadlock.
    let mut taken: Vec<Job> = Vec::new();
    if let Ok(mut q) = JOBS.lock() {
        std::mem::swap(&mut taken, &mut *q);
    }
    for job in taken {
        job();
    }
}

/// Put the hand-off source in the main run loop. Main thread only, once.
fn install_queue() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let ctx = CFRunLoopSourceContext {
            version: 0,
            info: std::ptr::null_mut(),
            retain: None,
            release: None,
            copy_description: None,
            equal: None,
            hash: None,
            schedule: None,
            cancel: None,
            perform: Some(run_jobs),
        };
        let src = unsafe { CFRunLoopSourceCreate(std::ptr::null_mut(), 0, &ctx) };
        if src.is_null() {
            return;
        }
        unsafe {
            CFRunLoopAddSource(CFRunLoopGetMain(), src, kCFRunLoopCommonModes);
        }
        SOURCE.store(src, Ordering::Release);
    });
}

fn queue_job(job: Job) {
    if let Ok(mut q) = JOBS.lock() {
        q.push(job);
    }
    // A source only runs once it is signalled, and the loop only re-checks
    // sources when it is woken: both, from any thread, so the AppKit thread
    // picks the work up on its next loop turn rather than on a poll interval.
    let src = SOURCE.load(Ordering::Acquire);
    unsafe {
        if !src.is_null() {
            CFRunLoopSourceSignal(src);
        }
        CFRunLoopWakeUp(CFRunLoopGetMain());
    }
}

/// Run `f` on the AppKit thread and wait for its result. AppKit services this
/// work between events in the run loop `run_main` started, so the wait is one
/// loop turn, not one sleep interval.
pub fn on_main<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    queue_job(Box::new(move || {
        let _ = tx.send(f());
    }));
    match rx.recv() {
        Ok(v) => v,
        Err(_) => panic!("appkit thread did not run the queued block"),
    }
}

/// Queue `f` for the AppKit thread without waiting for it.
pub fn on_main_async<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    queue_job(Box::new(f));
}

/// A process without a bundle can still show windows; accessory keeps it out of
/// the Dock. Must be the first AppKit call, and on the main thread.
pub fn ensure_app() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        install_queue();
        let app = shared_app();
        send!(
            unsafe extern "C" fn(Id, Sel, i64) -> u8,
            app,
            "setActivationPolicy:",
            1
        );
        APP_READY.store(true, Ordering::Relaxed);
    });
}

/// Hand the main thread to AppKit and run until `stop_main`. Panels, menus and
/// drags are dispatched by this loop for as long as it runs.
pub fn run_main() {
    ensure_app();
    let app = shared_app();
    send!(unsafe extern "C" fn(Id, Sel) -> (), app, "run");
}

fn stop_app() {
    let app = shared_app();
    if app.is_null() {
        return;
    }
    send!(
        unsafe extern "C" fn(Id, Sel, Id) -> (),
        app,
        "stop:",
        std::ptr::null_mut()
    );
    // `stop:` only takes effect as the current event finishes, so wake the loop
    // with an application-defined event of our own.
    let ev = send!(
        unsafe extern "C" fn(Id, Sel, u64, CGPoint, u64, f64, i64, Id, i16, i64, i64) -> Id,
        cls("NSEvent"),
        "otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:",
        15u64, // NSEventTypeApplicationDefined
        CGPoint::default(),
        0u64,
        0.0f64,
        0i64,
        std::ptr::null_mut(),
        0i16,
        0i64,
        0i64
    );
    send!(
        unsafe extern "C" fn(Id, Sel, Id, u8) -> (),
        app,
        "postEvent:atStart:",
        ev,
        1u8
    );
}

/// Stop the AppKit loop from another thread, waiting until it has happened.
pub fn stop_main() {
    on_main(stop_app);
}

/// Stop the AppKit loop without waiting — safe once the loop has already
/// exited, where a synchronous hand-off would wait forever.
pub fn post_stop() {
    on_main_async(stop_app);
}

/* --------------------------------------------------------------- windows */

/// Create a titled, closable window and return (window, content view). It is
/// left off screen: the plugin view is embedded first, then `show_window`.
pub fn new_window(title: &str, w: f64, h: f64) -> (Id, Id) {
    ensure_app();
    let alloc = send!(
        unsafe extern "C" fn(Id, Sel) -> Id,
        cls("NSWindow"),
        "alloc"
    );
    let style: u64 = 1 | 2 | 4 | 8; // titled | closable | miniaturizable | resizable
    let frame = CGRect::new(140.0, 140.0, w, h);
    let win = send!(
        unsafe extern "C" fn(Id, Sel, CGRect, u64, u64, u8) -> Id,
        alloc,
        "initWithContentRect:styleMask:backing:defer:",
        frame,
        style,
        2u64, // NSBackingStoreBuffered
        0u8
    );
    send!(
        unsafe extern "C" fn(Id, Sel, u8) -> (),
        win,
        "setReleasedWhenClosed:",
        0
    );
    let t = nsstring(title);
    send!(unsafe extern "C" fn(Id, Sel, Id) -> (), win, "setTitle:", t);

    let valloc = send!(unsafe extern "C" fn(Id, Sel) -> Id, cls("NSView"), "alloc");
    let view = send!(
        unsafe extern "C" fn(Id, Sel, CGRect) -> Id,
        valloc,
        "initWithFrame:",
        CGRect::new(0.0, 0.0, w, h)
    );
    send!(
        unsafe extern "C" fn(Id, Sel, Id) -> (),
        win,
        "setContentView:",
        view
    );
    (win, view)
}

/// Put a prepared window on screen and bring it to the front.
pub fn show_window(win: Id) {
    send!(
        unsafe extern "C" fn(Id, Sel, Id) -> (),
        win,
        "makeKeyAndOrderFront:",
        std::ptr::null_mut()
    );
    let app = shared_app();
    send!(
        unsafe extern "C" fn(Id, Sel, u8) -> (),
        app,
        "activateIgnoringOtherApps:",
        1
    );
}

/// Resize a window's content area so a resizable editor can grow.
pub fn set_content_size(win: Id, w: f64, h: f64) {
    send!(
        unsafe extern "C" fn(Id, Sel, CGSize) -> (),
        win,
        "setContentSize:",
        CGSize {
            width: w,
            height: h
        }
    );
}

/// The content view a plugin is embedded in.
pub fn content_view(win: Id) -> Id {
    send!(unsafe extern "C" fn(Id, Sel) -> Id, win, "contentView")
}

/// The window's content size, in points.
pub fn content_size(win: Id) -> (f64, f64) {
    let view = content_view(win);
    if view.is_null() {
        return (0.0, 0.0);
    }
    let frame = rect(view, "frame");
    (frame.size.width, frame.size.height)
}

/// A plain child view with the same frame and bounds, set to fill its parent.
/// Used as the scaled canvas a plugin editor is embedded in.
pub fn new_view(parent: Id, w: f64, h: f64) -> Id {
    let alloc = send!(unsafe extern "C" fn(Id, Sel) -> Id, cls("NSView"), "alloc");
    let view = send!(
        unsafe extern "C" fn(Id, Sel, CGRect) -> Id,
        alloc,
        "initWithFrame:",
        CGRect::new(0.0, 0.0, w, h)
    );
    if view.is_null() {
        return view;
    }
    // NSViewWidthSizable | NSViewHeightSizable
    send!(
        unsafe extern "C" fn(Id, Sel, u64) -> (),
        view,
        "setAutoresizingMask:",
        2u64 | 16u64
    );
    send!(
        unsafe extern "C" fn(Id, Sel, Id) -> (),
        parent,
        "addSubview:",
        view
    );
    view
}

pub fn first_subview(view: Id) -> Id {
    let subs = send!(unsafe extern "C" fn(Id, Sel) -> Id, view, "subviews");
    if subs.is_null() {
        return std::ptr::null_mut();
    }
    let count: u64 = send!(unsafe extern "C" fn(Id, Sel) -> u64, subs, "count");
    if count == 0 {
        return std::ptr::null_mut();
    }
    send!(
        unsafe extern "C" fn(Id, Sel, u64) -> Id,
        subs,
        "objectAtIndex:",
        0u64
    )
}

pub fn bounds_size(view: Id) -> (f64, f64) {
    let r = rect(view, "bounds");
    (r.size.width, r.size.height)
}

pub fn set_bounds_size(view: Id, w: f64, h: f64) {
    send!(
        unsafe extern "C" fn(Id, Sel, CGSize) -> (),
        view,
        "setBoundsSize:",
        CGSize {
            width: w,
            height: h
        }
    );
}

/// The largest content area a normal window can occupy on the screen it is
/// on. AppKit silently clamps a window to this when it is ordered front, which
/// is why a fixed-size plugin editor larger than the display ends up cropped;
/// callers can use this to ask the plugin for a size that actually fits.
pub fn screen_content_limit(win: Id) -> (f64, f64) {
    let screen = send!(unsafe extern "C" fn(Id, Sel) -> Id, win, "screen");
    let screen = if screen.is_null() {
        send!(
            unsafe extern "C" fn(Id, Sel) -> Id,
            cls("NSScreen"),
            "mainScreen"
        )
    } else {
        screen
    };
    if screen.is_null() {
        return (f64::INFINITY, f64::INFINITY);
    }
    let visible = rect(screen, "visibleFrame");
    let frame = rect(win, "frame");
    let (_, content_h) = content_size(win);
    let chrome = (frame.size.height - content_h).max(0.0);
    (
        visible.size.width,
        (visible.size.height - chrome).max(200.0),
    )
}

pub fn close_window(win: Id) {
    if win.is_null() {
        return;
    }
    // The window is created with `setReleasedWhenClosed:NO`, so closing it
    // leaves our +1 ownership in place; release that here or a window that is
    // rejected (a remote editor, say) would stay allocated for the process.
    send!(unsafe extern "C" fn(Id, Sel) -> (), win, "close");
    send!(unsafe extern "C" fn(Id, Sel) -> (), win, "release");
}

/// Size of the view the plugin put in our window. Some formats only report a
/// real size once attached, so this is the authoritative answer.
pub fn first_subview_size(view: Id) -> Option<(f64, f64)> {
    let subs = send!(unsafe extern "C" fn(Id, Sel) -> Id, view, "subviews");
    let count: u64 = send!(unsafe extern "C" fn(Id, Sel) -> u64, subs, "count");
    if count == 0 {
        return None;
    }
    let sub = send!(
        unsafe extern "C" fn(Id, Sel, u64) -> Id,
        subs,
        "objectAtIndex:",
        0u64
    );
    let frame = rect(sub, "frame");
    if frame.size.width > 1.0 && frame.size.height > 1.0 {
        Some((frame.size.width, frame.size.height))
    } else {
        None
    }
}

/// What the window's content view actually holds — proof a plugin put a view
/// inside it, rather than just accepting the attach call.
pub fn content_summary(win: Id) -> String {
    let view = send!(unsafe extern "C" fn(Id, Sel) -> Id, win, "contentView");
    if view.is_null() {
        return "no content view".into();
    }
    // The content view holds the scaling canvas; the plugin's views live one
    // level below it.
    let canvas = first_subview(view);
    let holder = if canvas.is_null() { view } else { canvas };
    let subs = send!(unsafe extern "C" fn(Id, Sel) -> Id, holder, "subviews");
    let count: u64 = send!(unsafe extern "C" fn(Id, Sel) -> u64, subs, "count");
    let frame = rect(view, "frame");
    format!(
        "content {}x{} with {} plugin subview(s)",
        frame.size.width, frame.size.height, count
    )
}

/// The Objective-C class name of an object, for a log line that says what a
/// plugin actually put in the window.
pub fn class_name(obj: Id) -> String {
    if obj.is_null() {
        return "nil".into();
    }
    unsafe {
        let p = object_getClassName(obj);
        if p.is_null() {
            return "?".into();
        }
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// A layer and what it holds, down a couple of levels: class, whether it has a
/// rendered image, and how many sublayers carry one.
fn layer_tree(layer: Id, depth: usize) -> String {
    if layer.is_null() {
        return "none".into();
    }
    let contents = call_id0(layer, "contents");
    let subs = call_id0(layer, "sublayers");
    let n: u64 = if subs.is_null() {
        0
    } else {
        send!(unsafe extern "C" fn(Id, Sel) -> u64, subs, "count")
    };
    let mut s = format!(
        "{} contents={} sublayers={n}",
        class_name(layer),
        if contents.is_null() { "no" } else { "yes" }
    );
    if depth > 0 {
        for i in 0..n.min(4) {
            let sub = send!(
                unsafe extern "C" fn(Id, Sel, u64) -> Id,
                subs,
                "objectAtIndex:",
                i
            );
            s.push_str(" > ");
            s.push_str(&layer_tree(sub, depth - 1));
        }
    }
    s
}

/// A view and the layers under it, for the editor log.
pub fn view_report(view: Id, depth: usize) -> String {
    if view.is_null() {
        return "nil".into();
    }
    let frame = rect(view, "frame");
    let wants: u8 = send!(unsafe extern "C" fn(Id, Sel) -> u8, view, "wantsLayer");
    let layer = call_id0(view, "layer");
    let subs = call_id0(view, "subviews");
    let count: u64 = if subs.is_null() {
        0
    } else {
        send!(unsafe extern "C" fn(Id, Sel) -> u64, subs, "count")
    };
    let hidden: u8 = send!(unsafe extern "C" fn(Id, Sel) -> u8, view, "isHidden");
    let mut s = format!(
        "{} {}x{} wantsLayer={} hidden={} layer=[{}]",
        class_name(view),
        frame.size.width,
        frame.size.height,
        if wants != 0 { "yes" } else { "no" },
        if hidden != 0 { "yes" } else { "no" },
        layer_tree(layer, 1)
    );
    if depth > 0 {
        for i in 0..count.min(4) {
            let sub = send!(
                unsafe extern "C" fn(Id, Sel, u64) -> Id,
                subs,
                "objectAtIndex:",
                i
            );
            s.push_str(" > ");
            s.push_str(&view_report(sub, depth - 1));
        }
    }
    s
}

/// The window and the view tree inside it: whether it is key and on screen, and
/// what the plugin's view did with layers.
pub fn window_report(win: Id) -> String {
    if win.is_null() {
        return "no window".into();
    }
    let key: u8 = send!(unsafe extern "C" fn(Id, Sel) -> u8, win, "isKeyWindow");
    let visible: u8 = send!(unsafe extern "C" fn(Id, Sel) -> u8, win, "isVisible");
    let occ: u64 = send!(unsafe extern "C" fn(Id, Sel) -> u64, win, "occlusionState");
    let scale: f64 = send!(
        unsafe extern "C" fn(Id, Sel) -> f64,
        win,
        "backingScaleFactor"
    );
    let content = send!(unsafe extern "C" fn(Id, Sel) -> Id, win, "contentView");
    let number: i64 = send!(unsafe extern "C" fn(Id, Sel) -> i64, win, "windowNumber");
    // An app that is not active cannot have a key window, and a plugin editor
    // view is served to the window: both are worth seeing together.
    let app = shared_app();
    let active: u8 = send!(unsafe extern "C" fn(Id, Sel) -> u8, app, "isActive");
    let policy: i64 = send!(
        unsafe extern "C" fn(Id, Sel) -> i64,
        app,
        "activationPolicy"
    );
    format!(
        "key={} visible={} number={number} occlusion={occ:#x} scale={scale} appActive={} policy={policy} content=[{}]",
        key != 0,
        visible != 0,
        active != 0,
        view_report(content, 3)
    )
}

pub fn is_visible(win: Id) -> bool {
    if win.is_null() {
        return false;
    }
    send!(unsafe extern "C" fn(Id, Sel) -> u8, win, "isVisible") != 0
}

/* --------------------------------------------------------- foreign views */
//
// Audio Units hand the host an `NSView` they made themselves, so the host needs
// a little more than window control: class lookup, a couple of message shapes
// and the retain/release that goes with them (this binary is not ARC).

/// `NSClassFromString` — resolved after the plugin's UI bundle is loaded.
pub fn class_named(name: &str) -> Id {
    let s = nsstring(name);
    unsafe { NSClassFromString(s) }
}

/// `[[cls alloc] init]`.
pub fn new_instance(cls: Id) -> Id {
    if cls.is_null() {
        return std::ptr::null_mut();
    }
    let obj = send!(unsafe extern "C" fn(Id, Sel) -> Id, cls, "alloc");
    if obj.is_null() {
        return obj;
    }
    send!(unsafe extern "C" fn(Id, Sel) -> Id, obj, "init")
}

pub fn responds(obj: Id, name: &str) -> bool {
    if obj.is_null() {
        return false;
    }
    send!(
        unsafe extern "C" fn(Id, Sel, Sel) -> u8,
        obj,
        "respondsToSelector:",
        sel(name)
    ) != 0
}

pub fn is_kind_of(obj: Id, class: &str) -> bool {
    if obj.is_null() {
        return false;
    }
    let c = class_named(class);
    if c.is_null() {
        return false;
    }
    send!(
        unsafe extern "C" fn(Id, Sel, Id) -> u8,
        obj,
        "isKindOfClass:",
        c
    ) != 0
}

pub fn call_id0(obj: Id, name: &str) -> Id {
    send!(unsafe extern "C" fn(Id, Sel) -> Id, obj, name)
}

/// `[obj name:arg]` returning an object.
pub fn call_id1(obj: Id, name: &str, arg: Id) -> Id {
    send!(unsafe extern "C" fn(Id, Sel, Id) -> Id, obj, name, arg)
}

/// `[obj name:au context:ctx]` — `initWithAudioUnit:withContext:`.
pub fn call_id2_ptr(obj: Id, name: &str, a: *mut c_void, b: *mut c_void) -> Id {
    send!(
        unsafe extern "C" fn(Id, Sel, *mut c_void, *mut c_void) -> Id,
        obj,
        name,
        a,
        b
    )
}

/// `[obj name:au withSize:size]` — `uiViewForAudioUnit:withSize:`, the newer
/// AU view entry point (NSSize is two doubles, passed by value).
pub fn call_id_ptr_size(obj: Id, name: &str, a: *mut c_void, w: f64, h: f64) -> Id {
    send!(
        unsafe extern "C" fn(Id, Sel, *mut c_void, CGSize) -> Id,
        obj,
        name,
        a,
        CGSize {
            width: w,
            height: h
        }
    )
}

pub fn set_obj(obj: Id, name: &str, arg: Id) {
    send!(unsafe extern "C" fn(Id, Sel, Id) -> (), obj, name, arg)
}

pub fn set_ptr(obj: Id, name: &str, arg: *mut c_void) {
    send!(
        unsafe extern "C" fn(Id, Sel, *mut c_void) -> (),
        obj,
        name,
        arg
    )
}

pub fn frame_of(view: Id) -> (f64, f64) {
    let r = rect(view, "frame");
    (r.size.width, r.size.height)
}

/// Place a plugin's view in our content view at `w`×`h`, resizing with it.
pub fn embed_view(parent: Id, child: Id, w: f64, h: f64) {
    // NSViewWidthSizable | NSViewHeightSizable.
    send!(
        unsafe extern "C" fn(Id, Sel, u64) -> (),
        child,
        "setAutoresizingMask:",
        2u64 | 16u64
    );
    send!(
        unsafe extern "C" fn(Id, Sel, CGRect) -> (),
        child,
        "setFrame:",
        CGRect::new(0.0, 0.0, w, h)
    );
    send!(
        unsafe extern "C" fn(Id, Sel, Id) -> (),
        parent,
        "addSubview:",
        child
    );
}

pub fn set_frame(view: Id, w: f64, h: f64) {
    send!(
        unsafe extern "C" fn(Id, Sel, CGRect) -> (),
        view,
        "setFrame:",
        CGRect::new(0.0, 0.0, w, h)
    );
}

pub fn take_out_of_view(view: Id) {
    send!(
        unsafe extern "C" fn(Id, Sel) -> (),
        view,
        "removeFromSuperview"
    )
}

pub fn retain_obj(obj: Id) {
    send!(unsafe extern "C" fn(Id, Sel) -> Id, obj, "retain");
}

pub fn release_obj(obj: Id) {
    send!(unsafe extern "C" fn(Id, Sel) -> (), obj, "release")
}
