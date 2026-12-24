//! The host's window shell: AppKit on macOS, Win32 on Windows.
//!
//! Everything in `main.rs` that needs a window thread goes through this module,
//! so the socket code, the editor flow and the shutdown path are written once.
//! On macOS it is a thin re-export of `cocoa` and `editor`; on Windows it is
//! the job queue in `daruma_platform::win32` plus `editor_win`.

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub type Window = *mut std::ffi::c_void;

#[cfg(target_os = "macos")]
mod imp {
    pub use crate::cocoa::{
        close_window, content_summary, ensure_app, is_visible, on_main, on_main_async, post_stop,
        run_main, stop_main, window_report,
    };

    pub mod editors {
        pub use crate::editor::{close, open, settle, still_open, EditorWindow};

        /// The user closed the window and AppKit runs the teardown; unlike the
        /// Win32 frame, there is no hidden handle to destroy here.
        pub fn release_handle(_window: *mut std::ffi::c_void) {}
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::Window;

    /// Xlib opens its display in `run_main`; nothing has to be initialised
    /// before the socket starts, so this is deliberately empty.
    pub fn ensure_app() {}

    /// The X11 event loop. It runs on the process main thread, which is also
    /// the thread plugin GUI calls must use.
    pub fn run_main() {
        daruma_platform::x11::run();
    }

    pub fn stop_main() {
        daruma_platform::x11::stop();
    }

    /// Same as `stop_main`, from a thread that may already be unwinding.
    pub fn post_stop() {
        daruma_platform::x11::stop();
    }

    /// Run `f` on the X11 thread and wait for its result.
    pub fn on_main<T, F>(f: F) -> T
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        daruma_platform::x11::on_main(f)
    }

    pub fn on_main_async<F>(f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        daruma_platform::x11::on_main_async(f)
    }

    pub fn is_visible(window: Window) -> bool {
        daruma_platform::x11::is_alive(window)
    }

    pub fn close_window(window: Window) {
        daruma_platform::x11::destroy(window);
    }

    pub fn content_summary(window: Window) -> String {
        if !daruma_platform::x11::is_alive(window) {
            return "no window".into();
        }
        let (w, h) = daruma_platform::x11::client_size_of(window);
        format!("x11 client {w}x{h}")
    }

    pub fn window_report(window: Window) -> String {
        crate::editor_linux::report(window)
    }

    pub mod editors {
        pub use crate::editor_linux::{close, open, settle, still_open, EditorWindow};

        /// Destroy the frame after the plugin GUI has been detached.
        pub fn release_handle(window: *mut std::ffi::c_void) {
            daruma_platform::x11::destroy(window);
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::Window;

    /// Per-monitor DPI awareness, so a plugin's pixel size is its real size and
    /// the window is not stretched by the system. Failure is harmless: an older
    /// Windows keeps the process DPI-unaware and everything is scaled once.
    pub fn ensure_app() {
        #[link(name = "user32")]
        extern "system" {
            fn SetProcessDpiAwarenessContext(context: isize) -> i32;
        }
        const PER_MONITOR_AWARE_V2: isize = -4;
        unsafe {
            let _ = SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2);
        }
    }

    /// The editor thread's loop. It serves windows and jobs until `stop`.
    pub fn run_main() {
        daruma_platform::win32::run();
    }

    /// End the loop and wait for nothing: callers are leaving.
    pub fn stop_main() {
        daruma_platform::win32::stop();
    }

    /// Same as `stop_main`, from a thread that may already be unwinding.
    pub fn post_stop() {
        daruma_platform::win32::stop();
    }

    /// Run `f` on the window thread and wait for its result. The Windows
    /// counterpart of `cocoa::on_main`.
    pub fn on_main<T, F>(f: F) -> T
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let (tx, rx) = std::sync::mpsc::channel();
        daruma_platform::win32::post(move || {
            let _ = tx.send(f());
        });
        match rx.recv() {
            Ok(value) => value,
            // The loop stopped between the post and the job: the host is going
            // away, so there is no window to wait for.
            Err(_) => panic!("the editor thread stopped before the job ran"),
        }
    }

    pub fn on_main_async<F>(f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        daruma_platform::win32::post(f);
    }

    pub fn is_visible(window: Window) -> bool {
        daruma_platform::win32::is_alive(window)
    }

    pub fn close_window(window: Window) {
        crate::editor_win::release_handle(window);
    }

    pub fn content_summary(window: Window) -> String {
        if !daruma_platform::win32::is_alive(window) {
            return "no window".into();
        }
        let (w, h) = daruma_platform::win32::client_size_of(window);
        format!("client {w}x{h}")
    }

    pub fn window_report(window: Window) -> String {
        crate::editor_win::report(window)
    }

    pub mod editors {
        pub use crate::editor_win::{close, open, settle, still_open, EditorWindow};

        /// A user-closed window is hidden, not destroyed, so the plugin's GUI
        /// can be detached first. The host destroys the handle after that.
        pub fn release_handle(window: *mut std::ffi::c_void) {
            crate::editor_win::release_handle(window);
        }
    }
}

pub use imp::*;
