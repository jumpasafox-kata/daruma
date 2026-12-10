//! The CLAP `gui` API name for the platform whose window host is in use.
//!
//! `clap_plugin_gui.create` takes the name of the window system the plugin
//! should draw into. The name and the handle that follows it in `clap_window`
//! are the only part of editor hosting that changes between platforms; the
//! ABI around them is the same everywhere.

use std::ffi::c_char;

/// What `clap.gui` calls this platform's window API.
#[cfg(target_os = "macos")]
pub const API: &str = "cocoa";
#[cfg(windows)]
pub const API: &str = "win32";
#[cfg(all(unix, not(target_os = "macos")))]
pub const API: &str = "x11";

/// The same name, NUL-terminated for the vtable call. A byte string is a plain
/// static, so no allocation and no initialisation race.
#[cfg(target_os = "macos")]
pub const API_C: &[u8] = b"cocoa\0";
#[cfg(windows)]
pub const API_C: &[u8] = b"win32\0";
#[cfg(all(unix, not(target_os = "macos")))]
pub const API_C: &[u8] = b"x11\0";

/// The pointer the plugin is given. The bytes live for the whole process.
pub fn api_ptr() -> *const c_char {
    API_C.as_ptr() as *const c_char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_api_name_is_terminated_and_known() {
        assert!(["cocoa", "win32", "x11"].contains(&API));
        assert_eq!(&API_C[..API.len()], API.as_bytes());
        assert_eq!(*API_C.last().unwrap(), 0, "the C string is terminated");
        assert!(!api_ptr().is_null());
    }
}
