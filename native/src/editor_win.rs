//! One Win32 window per open plugin editor.
//!
//! This is the Windows half of `editor.rs`. The plugin's GUI is created into a
//! real window on the editor thread, the window is sized to what the plugin
//! asks for, and the user can close it with the red button while the host
//! keeps playing.
//!
//! `open`, `close` and detach touch the plugin while the render thread is held
//! off by `Shared::hold_plugins`, exactly as on macOS. VST2 `effEditIdle` and
//! `audioMasterSizeWindow` resizes do not take that gate: a repeating timer on
//! the editor thread (the one serving `win32::run`) calls them beside audio.

use crate::plugin::{EditorError, Plugin};
use daruma_platform::win32;
use std::ffi::c_void;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

/// VST2 editors expect effEditIdle about as often as a screen frame; 16 ms is
/// smooth for meters without making the editor thread busy.
const VST2_IDLE_INTERVAL: Duration = Duration::from_millis(16);

fn cancel_idle(window: *mut c_void) {
    win32::clear_timers_for(window);
}

pub struct EditorWindow {
    /// The `HWND`, kept as an opaque handle like the NSWindow on macOS.
    pub window: *mut c_void,
    /// Cleared before the window is closed, so a delayed report cannot touch a
    /// window that is already gone.
    pub alive: Arc<AtomicBool>,
}

// The handle is a raw HWND, but no thread other than the editor thread ever
// dereferences it: window work is posted through `shell::on_main`, and the map
// holding these is a list of handles, not a way into the window. Moving one
// between threads is what lets each client window have its own socket thread.
unsafe impl Send for EditorWindow {}

/// Create the plugin's editor window at 760×520, then resize it to the size
/// the plugin reports. Windows plugin editors draw at fixed physical pixels;
/// the host does not scale them, so the client area is the plugin's size.
pub fn open(
    plugin: &mut Plugin,
    title: &str,
    alive: Arc<AtomicBool>,
) -> Result<(EditorWindow, u32, u32), EditorError> {
    let window = win32::Window::open(title, 760, 520).map_err(EditorError::new)?;
    let hwnd = window.hwnd();
    match plugin.attach_editor(hwnd, hwnd) {
        Ok((w, h)) => {
            let (w, h) = (w.max(1), h.max(1));
            window.set_client_size(w, h);
            // Tell the plugin the size it is drawn at, the same handshake the
            // macOS editor does after it fits a large editor to the screen.
            plugin.resize_editor(w, h);
            window.show();
            // `into_raw` hands ownership to the editor host: the window is
            // destroyed through `close`, and the liveness flag lives in its
            // window data, so it stays valid until the window is destroyed.
            let raw = window.into_raw();
            let mut size = (w, h);
            if let Some(handle) = plugin.editor_idle_handle() {
                // A plugin may have asked for a size between attach and this
                // point; apply it before the timer starts.
                if let Some((rw, rh)) = handle.take_resize() {
                    win32::set_client_size_of(raw, rw, rh);
                    size = (rw, rh);
                }
                let owner = raw as usize;
                win32::set_interval(raw, VST2_IDLE_INTERVAL, move || {
                    let hwnd = owner as *mut c_void;
                    if !win32::is_alive(hwnd) {
                        return;
                    }
                    // Both calls run on the editor thread, without the audio
                    // gate: effEditIdle keeps the plugin GUI repainting while
                    // the render thread keeps running at full rate. A resize
                    // requested from audioMasterSizeWindow is applied here.
                    if let Some((w, h)) = handle.idle() {
                        if win32::is_alive(hwnd) {
                            win32::set_client_size_of(hwnd, w, h);
                        }
                    }
                });
            }
            Ok((EditorWindow { window: raw, alive }, size.0, size.1))
        }
        Err(e) => {
            window.close();
            Err(e)
        }
    }
}

/// Windows has no host-side scaling canvas: a plugin's window is already the
/// size of its pixels. VST2 editors resize through audioMasterSizeWindow, which
/// the idle timer applies on the editor thread.
pub fn settle(_plugin: &mut Plugin, _window: *mut c_void) -> bool {
    false
}

pub fn close(plugin: &mut Plugin, window: *mut c_void) {
    cancel_idle(window);
    plugin.detach_editor();
    win32::destroy(window);
}

/// Release a window whose GUI is already detached (user close or host teardown).
pub fn release_handle(window: *mut c_void) {
    cancel_idle(window);
    win32::destroy(window);
}

pub fn still_open(win: &EditorWindow) -> bool {
    win.alive.load(std::sync::atomic::Ordering::Relaxed) && win32::is_alive(win.window)
}

/// What the window and its client area look like, for the host log.
pub fn report(window: *mut c_void) -> String {
    if !win32::is_alive(window) {
        return "no window".into();
    }
    let (w, h) = win32::client_size_of(window);
    format!("win32 hwnd 0x{:x}, client {w}x{h}", window as usize)
}
