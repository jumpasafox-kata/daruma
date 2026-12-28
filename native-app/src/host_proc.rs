//! Restarting the audio host under Rosetta for an Intel-only plugin.
//!
//! Daruma Native normally connects to the edo-host that the bundle launcher
//! started. When a plugin has no arm64 slice, the arm64 host cannot load it.
//! This module stops that host and starts the same binary through
//! `/usr/bin/arch -x86_64`. The new host watches this process and exits with
//! it, and the app's link worker reconnects and restores the session.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Find the edo-host binary: beside this executable in the app bundle, or in
/// the cargo target directory when run from `cargo run`.
pub fn host_binary() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join("edo-host");
            if beside.is_file() {
                return Some(beside);
            }
        }
    }
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../native/target/release/edo-host");
    dev.is_file().then_some(dev)
}

#[cfg(target_os = "macos")]
pub fn has_x86_64_slice(path: &Path) -> bool {
    Command::new("/usr/bin/lipo")
        .arg("-archs")
        .arg(path)
        .output()
        .map(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout)
                    .split_whitespace()
                    .any(|a| a == "x86_64")
        })
        .unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub fn rosetta_ready() -> bool {
    Command::new("/usr/bin/arch")
        .args(["-x86_64", "/usr/bin/true"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(unix)]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// PIDs listening on a loopback port, for a host whose hello gave no pid.
#[cfg(target_os = "macos")]
fn listeners(port: u16) -> Vec<i32> {
    let out = Command::new("/usr/sbin/lsof")
        .args([
            "-nP",
            &format!("-iTCP:{port}"),
            "-sTCP:LISTEN",
            "-t",
        ])
        .output();
    let Ok(out) = out else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .filter_map(|s| s.parse::<i32>().ok())
        .collect()
}

/// Stop the old host and wait for it to release its plugins and port.
#[cfg(target_os = "macos")]
fn stop_host(old_pid: Option<u32>, port: u16) {
    let mut pids: Vec<i32> = Vec::new();
    if let Some(pid) = old_pid {
        pids.push(pid as i32);
    }
    for pid in listeners(port) {
        if !pids.contains(&pid) {
            pids.push(pid);
        }
    }
    // Never signal ourselves.
    let me = std::process::id() as i32;
    pids.retain(|&p| p > 0 && p != me);
    for &pid in &pids {
        unsafe {
            kill(pid, 15);
        }
    }
    let deadline = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < deadline {
        if pids.iter().all(|&pid| unsafe { kill(pid, 0) } != 0) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    for &pid in &pids {
        if unsafe { kill(pid, 0) } == 0 {
            unsafe {
                kill(pid, 9);
            }
        }
    }
    // Let the listening socket close before the new host binds the port.
    let deadline = Instant::now() + Duration::from_millis(1000);
    while Instant::now() < deadline && !listeners(port).is_empty() {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Stop the connected host and start edo-host under Rosetta on the same port.
#[cfg(target_os = "macos")]
pub fn restart_under_rosetta(old_pid: Option<u32>, port: u16) -> Result<String, String> {
    let host = host_binary().ok_or("edo-host was not found beside Daruma Native")?;
    if !has_x86_64_slice(&host) {
        return Err(format!(
            "{} has no Intel slice, so Rosetta cannot run it",
            host.display()
        ));
    }
    if !rosetta_ready() {
        return Err("Rosetta is not installed, so Intel-only plugins cannot run".into());
    }
    stop_host(old_pid, port);
    let mut cmd = Command::new("/usr/bin/arch");
    cmd.arg("-x86_64")
        .arg(&host)
        .args(["--serve", "--port", &port.to_string()]);
    // Unix watches its parent process directly, so the host exits with the app.
    cmd.args(["--watch-parent", "--parent-pid", &std::process::id().to_string()])
        .stdin(std::process::Stdio::null());
    let tmp = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let log = tmp.join("daruma-native-host.log");
    if let Ok(f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
    {
        if let Ok(err) = f.try_clone() {
            cmd.stdout(std::process::Stdio::from(f))
                .stderr(std::process::Stdio::from(err));
        }
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("could not start edo-host under Rosetta: {e}"))?;
    let pid = child.id();
    // Wait until the new host answers on its port, then let the link worker
    // reconnect. A plain TCP probe is what the Tauri shell uses too.
    let deadline = Instant::now() + Duration::from_secs(8);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    while Instant::now() < deadline {
        if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok() {
            return Ok(format!("edo-host running under Rosetta (pid {pid})"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "the Rosetta audio host did not answer on 127.0.0.1:{port}"
    ))
}

#[cfg(not(target_os = "macos"))]
pub fn restart_under_rosetta(_old_pid: Option<u32>, _port: u16) -> Result<String, String> {
    Err("Rosetta switching is only available on macOS".into())
}
