//! One X11 window per open plugin editor.
//!
//! This is the Linux half of `editor.rs` and the counterpart of `editor_win.rs`.
//! The window is created on the X11 thread, the plugin's GUI is parented into
//! it, and the frame is sized to the plugin's requested size. On Wayland the
//! display is XWayland, so the same path serves both sessions.
//!
//! The plugin is only touched while `Shared::hold_plugins` keeps the render
//! callback out of it, exactly as on macOS and Windows.

use crate::plugin::{EditorError, Plugin};
use daruma_platform::x11;
use std::ffi::c_void;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct EditorWindow {
    /// The X11 window id, kept opaque like the NSWindow and HWND handles.
    pub window: *mut c_void,
    /// Shared with the X11 frame; cleared on WM_DELETE_WINDOW or destruction.
    pub alive: Arc<AtomicBool>,
}

// The XID is used only on the X11 thread; moving it between threads lets each
// client connection own its editor list.
unsafe impl Send for EditorWindow {}

/// Create the editor frame, attach the plugin, then show it at the plugin's
/// size. Linux plugin editors draw at fixed pixels, so the frame has no scaling
/// canvas: the client area is the plugin's size.
pub fn open(
    plugin: &mut Plugin,
    title: &str,
    alive: Arc<AtomicBool>,
) -> Result<(EditorWindow, u32, u32), EditorError> {
    let window =
        x11::Window::open_with_alive(title, 760, 520, alive.clone()).map_err(EditorError::new)?;
    let xid = window.id();
    match plugin.attach_editor(xid, xid) {
        Ok((w, h)) => {
            let (w, h) = (w.max(1), h.max(1));
            // The frame exists before the plugin does; make it the size the
            // plugin asked for, and tell the plugin the size it is drawn at.
            window.set_client_size(w, h);
            plugin.resize_editor(w, h);
            window.show();
            let raw = window.into_raw();
            Ok((EditorWindow { window: raw, alive }, w, h))
        }
        Err(e) => {
            window.close();
            Err(e)
        }
    }
}

/// Linux has no host-side scaling canvas: the plugin's window is already the
/// size of its pixels. Nothing to re-fit after the first layout pass.
pub fn settle(_plugin: &mut Plugin, _window: *mut c_void) -> bool {
    false
}

pub fn close(plugin: &mut Plugin, window: *mut c_void) {
    plugin.detach_editor();
    x11::destroy(window);
}

pub fn still_open(win: &EditorWindow) -> bool {
    win.alive.load(std::sync::atomic::Ordering::Relaxed) && x11::is_alive(win.window)
}

/// What the window and its client area look like, for the host log.
pub fn report(window: *mut c_void) -> String {
    x11::report(window)
}
