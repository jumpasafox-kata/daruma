//! Which slice a plugin binary carries, and which slice probes it.
//!
//! On an Apple silicon Mac an Intel-only plugin cannot load into the arm64
//! host, and a plugin with no Intel slice cannot load into the Rosetta host.
//! The scanner still has to list both, or a plugin would vanish from the
//! browser depending on which host is running. Probe children therefore run as
//! the slice the bundle carries: `/usr/bin/arch -x86_64` under Rosetta for an
//! Intel-only bundle, and the native arm64 slice for one with no Intel slice.

use std::path::Path;
use std::process::Command;

/// True when this host is Apple silicon and the error is the loader refusing a
/// binary for its architecture. The app turns that into a restart under Rosetta.
pub fn needs_rosetta(error: &str) -> bool {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let lower = error.to_ascii_lowercase();
        lower.contains("wrong architecture")
            || lower.contains("incompatible architecture")
            || lower.contains("no suitable image found")
            || lower.contains("bad cpu type")
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        let _ = error;
        false
    }
}

/// A command that runs `exe` as a probe child for the plugin at `binary`.
/// `exe` is this host binary, so its slice has to match the plugin's. On other
/// platforms, and when Rosetta is missing, this is the host binary itself.
pub fn probe_command(exe: &Path, binary: Option<&Path>) -> Command {
    #[cfg(target_os = "macos")]
    {
        if let Some(binary) = binary {
            if let Some(slice) = probe_slice(binary) {
                let mut cmd = Command::new("/usr/bin/arch");
                cmd.arg(format!("-{slice}")).arg(exe);
                return cmd;
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = binary;
    Command::new(exe)
}

/// The architecture a probe child has to run as, or `None` when the host's own
/// slice is the only one available or needed.
#[cfg(target_os = "macos")]
fn probe_slice(binary: &Path) -> Option<&'static str> {
    let archs = binary_archs(binary)?;
    let has_arm = archs.iter().any(|a| a == "arm64" || a == "arm64e");
    let has_intel = archs.iter().any(|a| a == "x86_64");
    match std::env::consts::ARCH {
        "aarch64" if has_intel && !has_arm && rosetta_installed() => Some("x86_64"),
        "x86_64" if has_arm && !has_intel => Some("arm64"),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn binary_archs(binary: &Path) -> Option<Vec<String>> {
    let out = Command::new("/usr/bin/lipo")
        .arg("-archs")
        .arg(binary)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .map(str::to_string)
            .collect(),
    )
}

#[cfg(target_os = "macos")]
fn rosetta_installed() -> bool {
    use std::sync::OnceLock;
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        Command::new("/usr/bin/arch")
            .args(["-x86_64", "/usr/bin/true"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_architecture_refusal_is_recognised_only_on_an_arm_host() {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            assert!(needs_rosetta(
                "load failed: dlopen(...): no suitable image found. Did find: ... mach-o, but wrong architecture"
            ));
            assert!(!needs_rosetta("load failed: symbol missing"));
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        assert!(!needs_rosetta("wrong architecture"));
    }
}
