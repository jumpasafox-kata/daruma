//! Loading plugin binaries, portable across the host platforms.
//!
//! CLAP (and, later, VST3) hand the host a path to a shared library and expect
//! it to be mapped into the process. `Dso` is the only place that knows how a
//! platform does that: `dlopen` on Unix, `LoadLibraryExW` on Windows. The rest
//! of the host deals in `Dso::open` and `Dso::sym`.

use std::ffi::{c_char, c_void, CString};
use std::path::Path;

/// A mapped plugin binary, unloaded when dropped.
pub struct Dso {
    handle: *mut c_void,
}

impl Dso {
    /// Map the library at `path`. The error text is the platform's own, because
    /// a missing dependency or a wrong architecture is the useful part.
    pub fn open(path: &Path) -> Result<Dso, String> {
        imp::open(path).map(|handle| Dso { handle })
    }

    /// Look up an exported symbol, or null when it is not there.
    pub fn sym(&self, name: &str) -> *mut c_void {
        imp::sym(self.handle, name)
    }
}

impl Drop for Dso {
    fn drop(&mut self) {
        imp::close(self.handle);
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::ffi::CStr;
    use std::os::raw::c_int;

    // The flags are not the same numbers on both Unix targets. On macOS
    // RTLD_LOCAL is 0x4; on glibc it is 0, and 0x4 means RTLD_NOLOAD, which
    // would make every load fail. Sharing one constant would break Linux
    // silently, so each platform gets its own.
    #[cfg(target_os = "macos")]
    const RTLD_FLAGS: c_int = 0x2 | 0x4; // RTLD_NOW | RTLD_LOCAL
    #[cfg(not(target_os = "macos"))]
    const RTLD_FLAGS: c_int = 0x2; // RTLD_NOW; RTLD_LOCAL is the default

    extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn dlerror() -> *mut c_char;
    }

    pub(super) fn open(path: &Path) -> Result<*mut c_void, String> {
        let c = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        let handle = unsafe { dlopen(c.as_ptr(), RTLD_FLAGS) };
        if handle.is_null() {
            Err(take_error()
                .unwrap_or_else(|| format!("dlopen {} failed with no message", path.display())))
        } else {
            Ok(handle)
        }
    }

    pub(super) fn sym(handle: *mut c_void, name: &str) -> *mut c_void {
        let Ok(c) = CString::new(name) else {
            return std::ptr::null_mut();
        };
        unsafe { dlsym(handle, c.as_ptr()) }
    }

    pub(super) fn close(handle: *mut c_void) {
        if !handle.is_null() {
            unsafe {
                dlclose(handle);
            }
        }
    }

    /// The message for the last failed `dl*` call. Reading it clears it.
    fn take_error() -> Option<String> {
        unsafe {
            let e = dlerror();
            if e.is_null() {
                None
            } else {
                Some(CStr::from_ptr(e).to_string_lossy().into_owned())
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    type Hmodule = *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> Hmodule;
        fn GetProcAddress(module: Hmodule, name: *const c_char) -> *mut c_void;
        fn FreeLibrary(module: Hmodule) -> i32;
    }

    /// Resolve the plugin's own dependencies from the plugin's folder, which is
    /// how a CLAP installer that ships DLLs beside the plugin expects to work.
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;

    pub(super) fn open(path: &Path) -> Result<*mut c_void, String> {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let module = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if module.is_null() {
            Err(crate::last_error())
        } else {
            Ok(module)
        }
    }

    pub(super) fn sym(handle: *mut c_void, name: &str) -> *mut c_void {
        let Ok(c) = CString::new(name) else {
            return std::ptr::null_mut();
        };
        unsafe { GetProcAddress(handle, c.as_ptr()) }
    }

    pub(super) fn close(handle: *mut c_void) {
        if !handle.is_null() {
            unsafe {
                FreeLibrary(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_library_reports_why() {
        let err = Dso::open(Path::new("/nonexistent/daruma/no-such-plugin.clap"))
            .map(|_| ())
            .expect_err("a path that does not exist cannot be loaded");
        assert!(!err.is_empty(), "the loader must say what went wrong");
    }

    #[cfg(unix)]
    #[test]
    fn a_system_library_loads_and_exports_symbols() {
        let dso = Dso::open(Path::new("/usr/lib/libSystem.B.dylib"))
            .or_else(|_| Dso::open(Path::new("libc.so.6")))
            .expect("the C library loads");
        let sym = dso.sym("malloc");
        assert!(!sym.is_null(), "malloc is exported");
        assert!(
            dso.sym("daruma_no_such_symbol_xyz").is_null(),
            "an absent symbol is null, not a guess"
        );
    }
}
