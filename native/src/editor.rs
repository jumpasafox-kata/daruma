//! One real macOS window per open plugin editor.
//!
//! Both functions here must run on the AppKit thread (the process's main
//! thread), because they create and close NSWindows. The caller holds
//! `Shared::hold_plugins` around them, so the render callback is not inside the
//! plugin while its view is being made or torn down — and because that gate is
//! one-sided, the callback never waits for us.

use crate::cocoa::{self, Id};
use crate::plugin::{EditorError, Plugin};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct EditorWindow {
    pub window: Id,
    /// Cleared before the window is closed. Delayed reports hold a clone and
    /// check it inside their main-thread job, so a queued report cannot touch
    /// an `NSWindow` AppKit has already freed.
    pub alive: Arc<AtomicBool>,
}

// The handle is a raw NSWindow pointer, but no thread other than AppKit's ever
// dereferences it: window work is marshalled through `cocoa::on_main`, and the
// map holding these is a list of handles, not a way into the window. Moving one
// between threads is what lets each client window have its own socket thread.
unsafe impl Send for EditorWindow {}

/// Shrink an editor to fit the screen without distorting it. A fixed-size
/// plugin can be larger than the display (Zebralette 3 is 1550×930 on a
/// 1440×900 laptop); the editor is drawn at its full size on a canvas whose
/// bounds are that size, and the canvas's frame is the largest size that fits.
/// AppKit scales everything between the two, so none of the editor is cropped.
fn fit(w: u32, h: u32, limit: (f64, f64)) -> (u32, u32) {
    let scale = (limit.0 / w.max(1) as f64)
        .min(limit.1 / h.max(1) as f64)
        .min(1.0);
    (
        ((w as f64 * scale).floor() as u32).max(1),
        ((h as f64 * scale).floor() as u32).max(1),
    )
}

pub fn open(
    plugin: &mut Plugin,
    title: &str,
    alive: Arc<AtomicBool>,
) -> Result<(EditorWindow, u32, u32), EditorError> {
    // The window goes up first and stays hidden: creating it is the slow part
    // and it does not need the plugin, so the render callback keeps running
    // until the embed itself.
    let (window, content) = cocoa::new_window(title, 760.0, 520.0);
    // The plugin is attached to this canvas rather than directly to the
    // window's content view. Setting the canvas bounds to the plugin's design
    // size and its frame to the screen-sized viewport makes AppKit scale the
    // plugin instead of clipping it.
    let canvas = cocoa::new_view(content, 760.0, 520.0);
    match plugin.attach_editor(canvas, window) {
        Ok((mut w, mut h)) => {
            // A view the plugin actually made knows its size better than
            // getSize() does before the first layout pass.
            if let Some((sw, sh)) = cocoa::first_subview_size(canvas) {
                w = sw.round() as u32;
                h = sh.round() as u32;
            }
            let limit = cocoa::screen_content_limit(window);
            let (tw, th) = fit(w, h, limit);
            cocoa::set_content_size(window, tw as f64, th as f64);
            cocoa::set_frame(canvas, tw as f64, th as f64);
            cocoa::set_bounds_size(canvas, w as f64, h as f64);
            // The plugin draws at its own size; the canvas supplies the scale.
            plugin.resize_editor(w, h);
            cocoa::show_window(window);
            Ok((EditorWindow { window, alive }, tw, th))
        }
        Err(e) => {
            cocoa::close_window(window);
            Err(e)
        }
    }
}

/// One late pass after the window is on screen. Some plugins pick their own
/// size on the first run-loop turn (Zebralette 3 does), after `open` has
/// already measured them; this keeps the canvas and the viewport in step with
/// that size, so a late-growing editor is scaled rather than cropped.
pub fn settle(plugin: &mut Plugin, window: Id) -> bool {
    let content = cocoa::content_view(window);
    let canvas = cocoa::first_subview(content);
    if canvas.is_null() {
        return false;
    }
    let plugin_view = cocoa::first_subview(canvas);
    if plugin_view.is_null() {
        return false;
    }
    let (pw, ph) = cocoa::frame_of(plugin_view);
    let (bw, bh) = cocoa::bounds_size(canvas);
    let (cw, ch) = cocoa::content_size(window);
    let (fw, fh) = cocoa::frame_of(canvas);
    let limit = cocoa::screen_content_limit(window);
    let mut changed = false;
    if (pw - bw).abs() > 0.5 || (ph - bh).abs() > 0.5 {
        // The plugin chose a new design size after the window appeared.
        cocoa::set_bounds_size(canvas, pw, ph);
        changed = true;
    }
    let (dw, dh) = cocoa::bounds_size(canvas);
    let (tw, th) = fit(dw.round() as u32, dh.round() as u32, limit);
    if (cw - tw as f64).abs() > 0.5 || (ch - th as f64).abs() > 0.5 {
        cocoa::set_content_size(window, tw as f64, th as f64);
        changed = true;
    }
    if (fw - tw as f64).abs() > 0.5 || (fh - th as f64).abs() > 0.5 {
        cocoa::set_frame(canvas, tw as f64, th as f64);
        changed = true;
    }
    if (pw - dw).abs() > 0.5 || (ph - dh).abs() > 0.5 {
        plugin.resize_editor(dw.round() as u32, dh.round() as u32);
        changed = true;
    }
    changed
}

pub fn close(plugin: &mut Plugin, window: Id) {
    plugin.detach_editor();
    cocoa::close_window(window);
}

/// The window server also closes windows on its own (red button, Cmd-W); this
/// lets the host drop editors whose window is gone.
pub fn still_open(win: &EditorWindow) -> bool {
    cocoa::is_visible(win.window)
}
