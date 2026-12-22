//! Platform plumbing shared by Daruma's plugin hosts.
//!
//! `dylib` maps a plugin binary into the process the way each OS does it,
//! `clap_paths` knows where CLAP plugins are installed on each OS, and `gui`
//! names the window API an editor is parented into. On Windows, `win32` is the
//! editor window host itself.
//!
//! This lives in its own crate because it builds for every target: the sidecar
//! as a whole cannot yet (its audio device and editor windows are CoreAudio and
//! AppKit), so a Windows port would otherwise have no way to check its platform
//! code. `cargo check --target x86_64-pc-windows-msvc` type-checks the Windows
//! loader and window host from any machine. VST3 reuses this layer when its
//! Windows port starts.

pub mod clap_paths;
pub mod dylib;
pub mod gui;
#[cfg(target_os = "linux")]
pub mod x11;
#[cfg(windows)]
pub mod win32;

/// The text for the last Win32 failure, from `GetLastError`. Public because the
/// sidecar's WASAPI module reports the same way.
#[cfg(windows)]
pub fn describe_last_error() -> String {
    last_error()
}

/// The text for the last Win32 failure, from `GetLastError`.
#[cfg(windows)]
pub(crate) fn last_error() -> String {
    use std::ffi::c_void;
    use std::os::raw::c_uint;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> c_uint;
        fn FormatMessageW(
            flags: c_uint,
            source: *const c_void,
            id: c_uint,
            lang: c_uint,
            buf: *mut u16,
            size: c_uint,
            args: *const c_void,
        ) -> c_uint;
    }

    const FROM_SYSTEM: c_uint = 0x1000;
    const IGNORE_INSERTS: c_uint = 0x200;

    let code = unsafe { GetLastError() };
    let mut buf = [0u16; 512];
    let n = unsafe {
        FormatMessageW(
            FROM_SYSTEM | IGNORE_INSERTS,
            std::ptr::null(),
            code,
            0,
            buf.as_mut_ptr(),
            buf.len() as c_uint,
            std::ptr::null(),
        )
    };
    if n == 0 {
        return format!("Windows error {code}");
    }
    String::from_utf16_lossy(&buf[..n as usize])
        .trim()
        .to_string()
}
