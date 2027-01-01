//! Desktop shell for Daruma Tauri.
//!
//! The UI is the same static build the browser uses; this process only gives it
//! a window and owns the lifecycle of the native audio host (`edo-host`), which
//! is bundled as a sidecar and speaks WebSocket on 127.0.0.1:8767. The
//! standalone development host (`bun run host`) keeps the browser on 8766, so
//! the app's host is its own to restart under Rosetta for an Intel-only editor.
//!
//! A third-party plugin can kill the host (it runs in-process). The supervisor
//! below notices that, restarts the host and records why, so the UI can rebuild
//! its session instead of going silent.

// A release build is a windowed app on Windows: without this the sidecar spawn
// and the window would sit behind a console that stays open for the session.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::Manager;

const HOST_PORT: u16 = 8767;
/// The signal that asks the host to tear its plugins down. Windows has no
/// SIGTERM; there the host is ended through its process handle instead.
#[cfg(unix)]
const SIGTERM: i32 = 15;
#[cfg(unix)]
const SIGKILL: i32 = 9;
/// How long the host gets to run its plugin teardown before being forced.
#[cfg(unix)]
const STOP_GRACE: Duration = Duration::from_millis(1500);
/// A host that dies more often than this within the window is not restarted:
/// a plugin that crashes on load would otherwise loop forever.
const MAX_RESTARTS: u32 = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(60);

#[cfg(unix)]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

struct HostState {
    child: Mutex<Option<Child>>,
    spawned_at: Mutex<Instant>,
    restarts: AtomicU32,
    shutting_down: AtomicBool,
    /// Run the host through Rosetta. An Intel-only plugin's editor can only be
    /// drawn by an Intel host, so this is what the app switches when a window
    /// would otherwise come up blank.
    intel: AtomicBool,
    /// On Linux, run the bundled Windows host under Wine instead of the native
    /// host. That is what lets the app load Windows VST2 DLLs.
    wine: AtomicBool,
    /// Set while `host_arch` is replacing the host, so a second request cannot
    /// stop the replacement and start it again.
    relaunching: AtomicBool,
}

/// Clears the switch flag however `host_arch` returns, errors included.
struct RelaunchFlag<'a>(&'a AtomicBool);

impl Drop for RelaunchFlag<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Ask the host to stop (it tears its plugins down on SIGTERM), and only force
/// it if it overstays the grace period.
///
/// Windows has no SIGTERM to send: `Child::kill` ends the process through its
/// handle, and the system releases the WASAPI stream when the process goes.
fn stop_host(child: &mut Child) {
    #[cfg(unix)]
    {
        // The host leads its own process group (see `spawn_host`). Signal the
        // group, not just the host: scan probes and sandbox helpers are in it,
        // and one left behind could keep the port it inherited, or keep a
        // hung plugin alive after the app has gone.
        let group = -(child.id() as i32);
        if unsafe { kill(group, SIGTERM) } != 0 {
            unsafe { kill(child.id() as i32, SIGTERM) };
        }
        let deadline = Instant::now() + STOP_GRACE;
        while Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }
        // A probe can still be alive after the host it belonged to has gone.
        if unsafe { kill(group, SIGKILL) } != 0 {
            let _ = child.kill();
        }
        let _ = child.wait();
    }
    #[cfg(not(unix))]
    {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Another instance (or `bun run host` during development) may already own the
/// port; the UI can use that host, so leave it alone.
fn host_is_listening() -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], HOST_PORT));
    TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok()
}

/// Run the macOS host from a helper app outside the main bundle.
///
/// LaunchServices takes the enclosing bundle's identity for any UI process
/// started from inside `Daruma Tauri.app`. A host at `Contents/MacOS/edo-host` that
/// opens AppKit for plugin editors therefore registers as a second "Daruma Tauri".
/// An AppleScript quit then goes to the host: its AppKit terminate exits the
/// host, the shell never gets the event, and the supervisor starts the host
/// again. The helper app below has its own bundle id, so `tell application
/// "Daruma Tauri"` is the shell and its quit path stops the host and exits. Being a
/// real bundle (not a bare file) also gives hosted AU editors the main bundle
/// they expect. Its executable and plist are replaced under per-process names
/// and renamed into place, so a running or second instance is never written
/// through.
#[cfg(target_os = "macos")]
fn macos_sidecar_copy(bundled: &Path, name: &str) -> Option<PathBuf> {
    use std::sync::OnceLock;

    static COPY: OnceLock<Option<PathBuf>> = OnceLock::new();
    COPY.get_or_init(|| {
        let home = std::env::var_os("HOME")?;
        let support = PathBuf::from(home).join("Library/Application Support/Daruma Tauri");
        let helper = support.join("Daruma Tauri Host.app");
        let macos = helper.join("Contents/MacOS");
        if let Err(e) = std::fs::create_dir_all(&macos) {
            note(&format!("could not create {}: {e}", macos.display()));
            return None;
        }
        let exe = macos.join(name);
        let staging = macos.join(format!("{name}.new-{}", std::process::id()));
        if let Err(e) = std::fs::copy(bundled, &staging) {
            note(&format!(
                "could not copy the audio host to {}: {e}; the bundled host will run instead (an AppleScript quit may stop only the host)",
                helper.display()
            ));
            return None;
        }
        if let Err(e) = std::fs::rename(&staging, &exe) {
            note(&format!("could not install {}: {e}", exe.display()));
            let _ = std::fs::remove_file(&staging);
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755));
        }
        let version = env!("CARGO_PKG_VERSION");
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>Daruma Tauri Host</string>
    <key>CFBundleExecutable</key><string>{name}</string>
    <key>CFBundleIdentifier</key><string>com.roseaudio.daruma.host</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>Daruma Tauri Host</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>CFBundleVersion</key><string>{version}</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
"#
        );
        let plist_path = helper.join("Contents/Info.plist");
        let plist_staging = helper
            .join("Contents")
            .join(format!("Info.plist.new-{}", std::process::id()));
        if let Err(e) = std::fs::write(&plist_staging, plist) {
            note(&format!("could not write {}: {e}", plist_path.display()));
        } else if let Err(e) = std::fs::rename(&plist_staging, &plist_path) {
            note(&format!("could not install {}: {e}", plist_path.display()));
        }
        // An earlier build ran the host as a bare file here; remove it so the
        // old identity cannot linger in the folder.
        let _ = std::fs::remove_file(support.join(name));
        exe.is_file().then_some(exe)
    })
    .clone()
}

fn sidecar_path() -> Option<PathBuf> {
    // The bundler drops the host next to the main executable under its plain
    // name; on Windows that name ends in `.exe`.
    let name = format!("edo-host{}", std::env::consts::EXE_SUFFIX);
    let exe = std::env::current_exe().ok()?;
    let bundled = exe.parent()?.join(&name);
    if bundled.is_file() {
        // On macOS the host must not run from inside the bundle; see above.
        #[cfg(target_os = "macos")]
        if let Some(copy) = macos_sidecar_copy(&bundled, &name) {
            return Some(copy);
        }
        return Some(bundled);
    }
    // `tauri dev`: use the workspace build product.
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../native/target/release")
        .join(name);
    dev.is_file().then_some(dev)
}

/// macOS keeps logs under `~/Library/Logs`; Windows has no such place, so the
/// app's own local data folder holds them. Both are per-user and survive a
/// rebuild, which is what makes a crash report readable afterwards.
fn log_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/Daruma Tauri");
    #[cfg(windows)]
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Daruma Tauri/logs");
    #[cfg(all(unix, not(target_os = "macos")))]
    let dir = PathBuf::from(std::env::var_os("HOME")?).join(".local/state/daruma");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// A GUI app has no terminal, so plugin and scan output goes to a log the user
/// can read afterwards. Restarts append, so a crash keeps the run-up to it.
fn log_file(append: bool) -> Option<std::fs::File> {
    let path = log_dir()?.join("host.log");
    let mut opts = std::fs::OpenOptions::new();
    // Append even on a fresh launch: the shell writes restart notes to the same
    // file, and a plain (non-append) child would overwrite them as it flushes.
    // Rust refuses append and truncate together, so a fresh launch opens with
    // write+truncate instead of failing to /dev/null.
    if append {
        opts.append(true);
    } else {
        opts.write(true).truncate(true);
    }
    opts.create(true).open(path).ok()
}

/// Record something the shell did, on stderr and in the same log as the host.
fn note(line: &str) {
    eprintln!("[daruma] {line}");
    let Some(dir) = log_dir() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir.join("host.log"))
    {
        use std::io::Write;
        let _ = writeln!(f, "[daruma] {line}");
    }
}

/// Start the bundled host. `intel` launches it through Rosetta, where an
/// Intel-only plugin loads in-process and draws its own editor instead of
/// being served to this arm64 process as a blank remote view. On Linux, `wine`
/// launches the bundled Windows host (`edo-host-wine.exe`) under Wine so
/// Windows VST2 plugins can load.
fn spawn_host(append_log: bool, intel: bool, wine: bool) -> Option<Child> {
    if host_is_listening() {
        return None;
    }
    #[cfg(target_os = "linux")]
    let path = if wine {
        wine_host_path()?
    } else {
        sidecar_path()?
    };
    #[cfg(not(target_os = "linux"))]
    let path = {
        let _ = wine;
        sidecar_path()?
    };
    let log = log_file(append_log);
    let stderr = log.as_ref().and_then(|f| f.try_clone().ok());
    // `arch` execs the host in place, so the parent it watches is still Daruma.
    // Rosetta is macOS' own, and `intel` can only be set there.
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let _ = wine;
        if intel {
            let mut cmd = Command::new("/usr/bin/arch");
            cmd.arg("-x86_64").arg(&path);
            cmd
        } else {
            Command::new(&path)
        }
    };
    #[cfg(target_os = "linux")]
    let mut cmd = {
        let _ = intel;
        if wine {
            let Some(program) = wine_command() else {
                note("could not start the Windows host: Wine is not installed");
                return None;
            };
            let mut cmd = Command::new(program);
            cmd.arg(&path);
            // The host reports this backend in its hello reply, and uses its
            // value to find Wine's Z: mapping of the Linux VST folders.
            cmd.env("DARUMA_WINE_HOST", "1");
            if let Some(home) = std::env::var_os("HOME") {
                cmd.env("DARUMA_LINUX_HOME", home);
            }
            cmd
        } else {
            Command::new(&path)
        }
    };
    #[cfg(windows)]
    let mut cmd = {
        let _ = (intel, wine);
        Command::new(&path)
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Own group, so `stop_host` can take the host's probes and plugin
        // helpers with it.
        cmd.process_group(0);
        // Under Wine the Windows host cannot open a Windows handle to this
        // app's Unix process id, so Linux asks the kernel to signal Wine when
        // Daruma exits instead.
        #[cfg(target_os = "linux")]
        if wine {
            const PR_SET_PDEATHSIG: i32 = 1;
            const SIGTERM: i32 = 15;
            extern "C" {
                fn prctl(option: i32, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> i32;
            }
            unsafe {
                cmd.pre_exec(move || {
                    prctl(PR_SET_PDEATHSIG, SIGTERM as u64, 0, 0, 0);
                    Ok(())
                });
            }
        }
    }
    cmd.args(["--serve", "--port"]).arg(HOST_PORT.to_string());
    if !wine {
        // The host exits by itself if this app is force-killed. Windows has no
        // getppid, so it gets this process's id and waits on the handle; under
        // Wine Linux uses the parent-death signal set above instead.
        cmd.arg("--watch-parent")
            .arg("--parent-pid")
            .arg(std::process::id().to_string());
    }
    cmd.stdin(Stdio::null())
        .stdout(log.map(Stdio::from).unwrap_or_else(Stdio::null))
        .stderr(stderr.map(Stdio::from).unwrap_or_else(Stdio::null));
    // The host is a console program. Without this flag Windows gives it a
    // console window of its own, which would blink up at every launch and
    // restart behind the app.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    // Wine's host relies on PR_SET_PDEATHSIG. Linux ties that signal to the
    // spawning thread, not the whole process, so the spawn runs on one dedicated
    // thread that lives as long as Daruma; otherwise a short-lived runtime
    // worker could end the child while the app is still open.
    #[cfg(target_os = "linux")]
    let spawned = if wine {
        spawn_on_keeper_thread(cmd)
    } else {
        cmd.spawn()
    };
    #[cfg(not(target_os = "linux"))]
    let spawned = cmd.spawn();
    match spawned {
        Ok(child) => Some(child),
        Err(e) => {
            note(&format!("could not start {}: {e}", path.display()));
            None
        }
    }
}

#[cfg(target_os = "linux")]
fn spawn_on_keeper_thread(cmd: Command) -> std::io::Result<Child> {
    use std::sync::mpsc;
    use std::sync::OnceLock;
    static SPAWNER: OnceLock<std::sync::Mutex<mpsc::Sender<(Command, mpsc::SyncSender<std::io::Result<Child>>)>>> =
        OnceLock::new();
    let sender = SPAWNER.get_or_init(|| {
        let (job_tx, job_rx) =
            mpsc::channel::<(Command, mpsc::SyncSender<std::io::Result<Child>>)>();
        let _ = std::thread::Builder::new()
            .name("wine-host-spawner".into())
            .spawn(move || {
                while let Ok((mut cmd, reply)) = job_rx.recv() {
                    let _ = reply.send(cmd.spawn());
                }
            });
        std::sync::Mutex::new(job_tx)
    });
    let (tx, rx) = mpsc::sync_channel(1);
    sender
        .lock()
        .map_err(|_| std::io::Error::other("the Wine spawner lock is poisoned"))?
        .send((cmd, tx))
        .map_err(|_| std::io::Error::other("the Wine spawner thread stopped"))?;
    rx.recv()
        .map_err(|_| std::io::Error::other("the Wine spawner thread stopped"))?
}

/// The bundled Windows host, run through Wine on Linux. The Linux package
/// carries it as `edo-host-wine.exe` next to `daruma`; a development build
/// falls back to the mingw target output.
#[cfg(target_os = "linux")]
fn wine_host_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundled = exe.parent()?.join("edo-host-wine.exe");
    if bundled.is_file() {
        return Some(bundled);
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../native/target/x86_64-pc-windows-gnu/release/edo-host.exe");
    dev.is_file().then_some(dev)
}

/// The Wine launcher to use, if one is installed. `DARUMA_WINE_BIN` overrides
/// the search; Debian and Ubuntu name the command `wine`, older setups may
/// have only `wine64`.
#[cfg(target_os = "linux")]
fn wine_command() -> Option<String> {
    let works = |program: &str| {
        Command::new(program)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    if let Some(program) = std::env::var_os("DARUMA_WINE_BIN") {
        let program = program.to_string_lossy().into_owned();
        if !program.is_empty() && works(&program) {
            return Some(program);
        }
    }
    for program in ["wine", "wine64"] {
        if works(program) {
            return Some(program.to_string());
        }
    }
    None
}

/// Whether this installation can run its host under Rosetta: the sidecar must
/// carry an Intel slice, and Rosetta itself must be installed. Checked before
/// an old host is stopped, so a refusal leaves the working one alone.
#[cfg(target_os = "macos")]
fn intel_ready(path: &Path) -> Result<(), String> {
    let out = Command::new("/usr/bin/lipo")
        .arg("-archs")
        .arg(path)
        .output()
        .map_err(|e| format!("could not read the audio host's architectures: {e}"))?;
    let archs = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() || !archs.split_whitespace().any(|a| a == "x86_64") {
        return Err(format!(
            "this build of Daruma Tauri has no Intel audio host ({}), so Rosetta cannot run one",
            archs.trim()
        ));
    }
    let rosetta = Command::new("/usr/bin/arch")
        .args(["-x86_64", "/usr/bin/true"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !rosetta {
        return Err("Rosetta is not installed, so Intel plugins cannot run".into());
    }
    Ok(())
}

/// Switch the audio host between this Mac's own architecture and Rosetta.
///
/// macOS serves an Intel-only Audio Unit's editor from another process to an
/// arm64 host, and that remote surface does not draw in a plain window. Loaded
/// by an Intel host, the same plugin draws its own view in-process, so the
/// window the user asked for exists there. The host is replaced rather than
/// duplicated: the page puts the session back on it through the same path a
/// crash uses, and its patches were captured before the switch.
///
/// The choice lasts for this session only. An Intel host cannot load a plugin
/// with no Intel slice, so one Reason window must not put every later launch on
/// Rosetta; a fresh launch starts native, and a plugin that needs the other
/// host asks for it again.
#[cfg(target_os = "macos")]
#[tauri::command]
async fn host_arch(
    state: tauri::State<'_, HostState>,
    arch: String,
) -> Result<String, String> {
    // Async so the stop-and-start, which waits for the old host to let go of
    // its plugins, does not freeze the window while it happens.
    let intel = match arch.as_str() {
        "intel" => true,
        "native" => false,
        other => return Err(format!("unknown audio host architecture: {other}")),
    };
    if state.shutting_down.load(Ordering::Relaxed) {
        return Err("Daruma Tauri is quitting".into());
    }
    if intel {
        let path = sidecar_path().ok_or("the audio host is missing from this app")?;
        intel_ready(&path)?;
    }
    if state.relaunching.swap(true, Ordering::SeqCst) {
        return Err("the audio host is already being restarted".into());
    }
    let _relaunching = RelaunchFlag(&state.relaunching);

    // The supervisor takes this same lock before it decides to respawn, so it
    // cannot start a second host halfway through this switch.
    let mut guard = state.child.lock().unwrap();
    if guard.is_none() && host_is_listening() {
        return Err(
            format!(
                "another audio host is already serving 127.0.0.1:{HOST_PORT}; it was started outside Daruma Tauri, so its architecture is not the app's to change"
            )
                .into(),
        );
    }
    state.intel.store(intel, Ordering::Relaxed);
    state.wine.store(false, Ordering::Relaxed);
    if let Some(mut old) = guard.take() {
        stop_host(&mut old);
    }
    match spawn_host(true, intel, false) {
        Some(child) => {
            note(&format!(
                "audio host restarted {} (pid {})",
                if intel { "under Rosetta" } else { "natively" },
                child.id()
            ));
            *guard = Some(child);
            *state.spawned_at.lock().unwrap() = Instant::now();
            state.restarts.store(0, Ordering::Relaxed);
            Ok(if intel { "intel" } else { "native" }.to_string())
        }
        None => Err("the audio host could not be started".into()),
    }
}

/// The saved Linux audio-host backend. A missing or unreadable file means the
/// native Linux host.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn read_host_choice(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .map(|text| text.trim() == "wine")
        .unwrap_or(false)
}

/// Save the Linux audio-host backend. Write a sibling then rename so a crash
/// mid-write leaves the previous choice readable.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn write_host_choice(path: &Path, wine: bool) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, if wine { "wine\n" } else { "native\n" })?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn host_choice_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("daruma").join("host-backend"))
}

#[cfg(target_os = "linux")]
fn load_host_choice() -> bool {
    host_choice_path()
        .map(|p| read_host_choice(&p))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn save_host_choice(wine: bool) {
    let Some(path) = host_choice_path() else {
        note("could not locate a config folder to remember the audio host choice");
        return;
    };
    if let Err(e) = write_host_choice(&path, wine) {
        note(&format!(
            "could not remember the audio host choice in {}: {e}",
            path.display()
        ));
    }
}

/// Switch the Linux audio host between the native Linux host (CLAP and LADSPA)
/// and the bundled Windows host under Wine (Windows VST2 and Windows CLAP).
/// The host is replaced as on macOS, and the page restores the session on it.
/// A successful choice is saved and used on the next launch.
#[cfg(target_os = "linux")]
#[tauri::command]
async fn host_arch(
    state: tauri::State<'_, HostState>,
    arch: String,
) -> Result<String, String> {
    let wine = match arch.as_str() {
        "wine" => true,
        "native" => false,
        other => return Err(format!("unknown audio host backend: {other}")),
    };
    if state.shutting_down.load(Ordering::Relaxed) {
        return Err("Daruma Tauri is quitting".into());
    }
    if wine {
        if wine_host_path().is_none() {
            return Err("the Windows plugin host (edo-host-wine.exe) is missing from this app".into());
        }
        if wine_command().is_none() {
            return Err(
                "Wine is not installed — install the wine package to load Windows VST2 plugins"
                    .into(),
            );
        }
    }
    if state.relaunching.swap(true, Ordering::SeqCst) {
        return Err("the audio host is already being restarted".into());
    }
    let _relaunching = RelaunchFlag(&state.relaunching);
    let mut guard = state.child.lock().unwrap();
    if guard.is_none() && host_is_listening() {
        return Err(format!(
            "another audio host is already serving 127.0.0.1:{HOST_PORT}; it was started outside Daruma Tauri, so its plugin host is not the app's to change"
        ));
    }
    state.wine.store(wine, Ordering::Relaxed);
    if let Some(mut old) = guard.take() {
        stop_host(&mut old);
    }
    match spawn_host(true, false, wine) {
        Some(child) => {
            note(&format!(
                "audio host restarted {} (pid {})",
                if wine { "under Wine" } else { "natively" },
                child.id()
            ));
            save_host_choice(wine);
            *guard = Some(child);
            *state.spawned_at.lock().unwrap() = Instant::now();
            state.restarts.store(0, Ordering::Relaxed);
            Ok(if wine { "wine" } else { "native" }.to_string())
        }
        None => Err("the audio host could not be started".into()),
    }
}

/// The same command on the platforms without Rosetta or Wine. The page may ask
/// (it does when an editor comes up blank); there is nothing to switch, so say
/// so instead of pretending the host changed.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[tauri::command]
async fn host_arch(
    _state: tauri::State<'_, HostState>,
    _arch: String,
) -> Result<String, String> {
    Err("this build cannot switch the audio host".into())
}

fn describe(status: &ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exit {code}"),
        None => "killed by signal".to_string(),
    }
}

/// Watch the host and bring it back if it dies. The UI notices the socket drop
/// by itself and reconnects; this side only has to make sure a host is there.
///
/// The port may already be someone else's — a second Daruma Tauri, or `bun run host`
/// during development. That host serves this app's window just as well, so the
/// supervisor says so once and leaves it alone rather than spawning a sidecar
/// that would die on the app's bind, count as a crash and run out of restarts.
fn supervise(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        // True while the host on the port is not ours (we did not spawn it).
        let mut borrowed = false;
        // Set when the restart budget runs out: a plugin that kills the host on
        // load must not loop, but the app should not stay mute for good either.
        let mut hold_until: Option<Instant> = None;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let Some(state) = handle.try_state::<HostState>() else {
                continue;
            };
            if state.shutting_down.load(Ordering::Relaxed) {
                return;
            }

            // Our own child comes first: while it is running there is nothing
            // to do, and the port being in use is then simply us. The lock is
            // held across the whole decision, a respawn included, so the
            // `host_arch` command cannot replace the host underneath it.
            let mut guard = state.child.lock().unwrap();
            // The flag may have been set while this thread waited for the lock
            // (the exit handler holds it while the host stops). Do not restart
            // a host the app is already quitting.
            if state.shutting_down.load(Ordering::Relaxed) {
                return;
            }
            let died = match guard.as_mut() {
                None => None,
                Some(child) => match child.try_wait() {
                    Ok(None) => continue,
                    Ok(Some(status)) => {
                        // A host that crashed can leave probe children behind;
                        // its group is still ours to clean up.
                        #[cfg(unix)]
                        unsafe {
                            kill(-(child.id() as i32), SIGKILL);
                        }
                        *guard = None;
                        Some(status)
                    }
                    Err(_) => continue,
                },
            };
            if let Some(status) = died {
                // A host that ran happily for a while starts the budget afresh.
                if state.spawned_at.lock().unwrap().elapsed() > RESTART_WINDOW {
                    state.restarts.store(0, Ordering::Relaxed);
                }
                note(&format!("audio host died ({})", describe(&status)));
            }

            // Somebody else owns the port: use their host, do not fight it.
            if host_is_listening() {
                if !borrowed {
                    borrowed = true;
                    note(&format!(
                        "another audio host is already serving 127.0.0.1:{HOST_PORT} — using it, and leaving its lifecycle to its owner"
                    ));
                }
                continue;
            }
            if borrowed {
                borrowed = false;
                note(&format!(
                    "that other audio host has gone; starting one on 127.0.0.1:{HOST_PORT}"
                ));
            }

            if let Some(until) = hold_until {
                if Instant::now() < until {
                    continue;
                }
                hold_until = None;
                state.restarts.store(0, Ordering::Relaxed);
            }

            let attempt = state.restarts.fetch_add(1, Ordering::Relaxed) + 1;
            if attempt > MAX_RESTARTS {
                let wait = RESTART_WINDOW.as_secs();
                note(&format!(
                    "audio host keeps dying; waiting {wait}s before trying again"
                ));
                hold_until = Some(Instant::now() + RESTART_WINDOW);
                state.restarts.store(0, Ordering::Relaxed);
                continue;
            }
            if attempt > 1 {
                note(&format!("restart {attempt}/{MAX_RESTARTS}"));
            }

            if state.shutting_down.load(Ordering::Relaxed) {
                return;
            }
            let intel = state.intel.load(Ordering::Relaxed);
            let wine = state.wine.load(Ordering::Relaxed);
            let mut respawned = None;
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(150));
                if let Some(child) = spawn_host(true, intel, wine) {
                    respawned = Some(child);
                    break;
                }
            }
            match respawned {
                Some(child) => {
                    note(&format!(
                        "audio host back up (pid {}{})",
                        child.id(),
                        if wine {
                            ", Wine"
                        } else if intel {
                            ", Rosetta"
                        } else {
                            ""
                        }
                    ));
                    *guard = Some(child);
                    *state.spawned_at.lock().unwrap() = Instant::now();
                }
                None => note("could not restart the audio host"),
            }
        }
    });
}

/// The menu bar. Preferences and Clear Pattern belong here rather than on the
/// surface, so the window keeps its one row of transport controls. Each item
/// calls a hook the page defines (`window.darumaMenu`), which keeps the menu
/// free of any JS API dependency.
fn build_menu(handle: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    build_menu_with(handle, &std::collections::HashMap::new())
}

/// Build the menu bar using the page's translated labels, keyed by the English
/// label. A missing key falls back to the English label, so the menu is always
/// complete even before the page has sent its language.
fn build_menu_with(
    handle: &tauri::AppHandle,
    labels: &std::collections::HashMap<String, String>,
) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    let l = |key: &str| labels.get(key).cloned().unwrap_or_else(|| key.to_string());
    let about = PredefinedMenuItem::about(handle, Some(l("About Daruma Tauri").as_str()), None)?;
    // Hide and Hide Others are macOS window-menu items. Linux has no
    // equivalent, and asking for one there fails the whole menu build.
    #[cfg(not(target_os = "linux"))]
    let hide = PredefinedMenuItem::hide(handle, Some(l("Hide").as_str()))?;
    #[cfg(not(target_os = "linux"))]
    let hide_others = PredefinedMenuItem::hide_others(handle, Some(l("Hide Others").as_str()))?;
    // `show_all` has no Windows or Linux equivalent; asking for it there fails,
    // and a menu the app cannot build is a window that never opens.
    #[cfg(target_os = "macos")]
    let show_all = PredefinedMenuItem::show_all(handle, Some(l("Show All").as_str()))?;
    let quit = PredefinedMenuItem::quit(handle, Some(l("Quit Daruma Tauri").as_str()))?;
    let app_menu = Submenu::with_items(
        handle,
        "Daruma Tauri",
        true,
        &[
            &about,
            &PredefinedMenuItem::separator(handle)?,
            #[cfg(not(target_os = "linux"))]
            &hide,
            #[cfg(not(target_os = "linux"))]
            &hide_others,
            #[cfg(target_os = "macos")]
            &show_all,
            &PredefinedMenuItem::separator(handle)?,
            &quit,
        ],
    )?;

    let clear = MenuItem::with_id(
        handle,
        "clear-pattern",
        l("Clear Lane…"),
        true,
        Some("CmdOrCtrl+Backspace"),
    )?;
    let undo = MenuItem::with_id(handle, "undo", l("Undo"), true, Some("CmdOrCtrl+Z"))?;
    let redo = MenuItem::with_id(handle, "redo", l("Redo"), true, Some("CmdOrCtrl+Shift+Z"))?;
    let prefs = MenuItem::with_id(
        handle,
        "preferences",
        l("Preferences…"),
        true,
        Some("CmdOrCtrl+,"),
    )?;
    let edit = Submenu::with_items(
        handle,
        l("Edit"),
        true,
        &[
            &undo,
            &redo,
            &PredefinedMenuItem::separator(handle)?,
            &clear,
            &PredefinedMenuItem::separator(handle)?,
            &prefs,
        ],
    )?;

    // MIDI in and out: the tuning travels as pitch bends, which is what lets a
    // song leave this app and still be the music it was written as.
    let new_project = MenuItem::with_id(
        handle,
        "new-project",
        l("New"),
        true,
        Some("CmdOrCtrl+N"),
    )?;
    let open = MenuItem::with_id(handle, "open", l("Open…"), true, Some("CmdOrCtrl+O"))?;
    let save = MenuItem::with_id(handle, "save", l("Save"), true, Some("CmdOrCtrl+S"))?;
    // Save As is its own item because it does its own thing: it names a file in
    // a folder of its own choosing, while Save writes the project it already
    // opened. A name that is already taken there is confirmed, never truncated
    // silently.
    let save_as = MenuItem::with_id(
        handle,
        "save-as",
        l("Save As…"),
        true,
        Some("CmdOrCtrl+Shift+S"),
    )?;
    let midi_out = MenuItem::with_id(handle, "export-midi", l("Export MIDI…"), true, None::<&str>)?;
    let midi_in = MenuItem::with_id(handle, "import-midi", l("Import MIDI…"), true, None::<&str>)?;
    let export = MenuItem::with_id(
        handle,
        "export",
        l("Export…"),
        true,
        Some("CmdOrCtrl+Shift+E"),
    )?;
    let file = Submenu::with_items(
        handle,
        l("File"),
        true,
        &[
            &new_project,
            &open,
            &PredefinedMenuItem::separator(handle)?,
            &save,
            &save_as,
            &PredefinedMenuItem::separator(handle)?,
            &export,
            &PredefinedMenuItem::separator(handle)?,
            &midi_out,
            &midi_in,
        ],
    )?;

    // View and editing commands: every one of them is reachable while the
    // pattern grid has focus, which is the point of the menu bar. The pattern
    // tools used to crowd the grid's toolbar; here they keep their accelerators
    // and stop taking a row from the writing surface.
    let view_pattern = MenuItem::with_id(
        handle,
        "view-pattern",
        l("Pattern"),
        true,
        Some("CmdOrCtrl+1"),
    )?;
    let view_roll = MenuItem::with_id(
        handle,
        "view-roll",
        l("Piano Scroll"),
        true,
        Some("CmdOrCtrl+3"),
    )?;
    let view_arranger = MenuItem::with_id(
        handle,
        "view-arranger",
        l("Arranger"),
        true,
        Some("CmdOrCtrl+2"),
    )?;
    let arranger_vertical = MenuItem::with_id(
        handle,
        "arranger-vertical",
        l("Vertical Arranger"),
        true,
        Some("CmdOrCtrl+Alt+V"),
    )?;
    // Language names stay in their own language, as they do in Preferences,
    // so a reader can find their language without knowing the current one.
    let lang_en = MenuItem::with_id(handle, "language-en", "English", true, None::<&str>)?;
    let lang_ru = MenuItem::with_id(handle, "language-ru", "Русский", true, None::<&str>)?;
    let lang_zh = MenuItem::with_id(handle, "language-zh", "简体中文", true, None::<&str>)?;
    let lang_es = MenuItem::with_id(handle, "language-es", "Español", true, None::<&str>)?;
    let lang_fr = MenuItem::with_id(handle, "language-fr", "Français", true, None::<&str>)?;
    let lang_ar = MenuItem::with_id(handle, "language-ar", "العربية", true, None::<&str>)?;
    let language = Submenu::with_items(
        handle,
        l("Language"),
        true,
        &[&lang_en, &lang_ru, &lang_zh, &lang_es, &lang_fr, &lang_ar],
    )?;
    let view = Submenu::with_items(
        handle,
        l("View"),
        true,
        &[
            &view_pattern,
            &view_roll,
            &view_arranger,
            &arranger_vertical,
            &PredefinedMenuItem::separator(handle)?,
            &language,
        ],
    )?;

    let chord = MenuItem::with_id(
        handle,
        "pattern-chord",
        l("Chordomat"),
        true,
        Some("CmdOrCtrl+K"),
    )?;
    let spiral = MenuItem::with_id(
        handle,
        "pattern-spiral",
        l("Snail Keys"),
        true,
        Some("CmdOrCtrl+J"),
    )?;
    let piano = MenuItem::with_id(
        handle,
        "pattern-piano",
        l("Piano Keys"),
        true,
        Some("CmdOrCtrl+I"),
    )?;
    let euclid = MenuItem::with_id(
        handle,
        "pattern-euclid",
        l("Euclidean Generator…"),
        true,
        Some("CmdOrCtrl+E"),
    )?;
    let generative = MenuItem::with_id(
        handle,
        "pattern-generate",
        l("PolyMetatron…"),
        true,
        Some("CmdOrCtrl+G"),
    )?;
    let automation = MenuItem::with_id(
        handle,
        "pattern-automation",
        l("Automation Canvas…"),
        true,
        None::<&str>,
    )?;
    let auto_record = MenuItem::with_id(
        handle,
        "pattern-auto-record",
        l("Automation Record"),
        true,
        Some("Alt+R"),
    )?;
    let pattern_new = MenuItem::with_id(
        handle,
        "pattern-new",
        l("New Pattern"),
        true,
        None::<&str>,
    )?;
    let pattern_dupe = MenuItem::with_id(
        handle,
        "pattern-dupe",
        l("Duplicate Pattern"),
        true,
        None::<&str>,
    )?;
    let order_add = MenuItem::with_id(
        handle,
        "order-add",
        l("Add to Order"),
        true,
        None::<&str>,
    )?;
    let order_del = MenuItem::with_id(
        handle,
        "order-del",
        l("Remove from Order"),
        true,
        None::<&str>,
    )?;
    let pattern = Submenu::with_items(
        handle,
        l("Pattern"),
        true,
        &[
            &chord,
            &spiral,
            &piano,
            &euclid,
            &generative,
            &PredefinedMenuItem::separator(handle)?,
            &automation,
            &auto_record,
            &PredefinedMenuItem::separator(handle)?,
            &pattern_new,
            &pattern_dupe,
            &order_add,
            &order_del,
        ],
    )?;

    let follow = MenuItem::with_id(handle, "follow", l("Follow Playhead"), true, None::<&str>)?;
    let song_loop = MenuItem::with_id(handle, "song-loop", l("Loop Song"), true, None::<&str>)?;
    let pattern_loop = MenuItem::with_id(
        handle,
        "pattern-loop",
        l("Loop Pattern"),
        true,
        None::<&str>,
    )?;
    let video_load = MenuItem::with_id(
        handle,
        "video-load",
        l("Load Reference Video…"),
        true,
        None::<&str>,
    )?;
    let video_remove = MenuItem::with_id(
        handle,
        "video-remove",
        l("Remove Reference Video"),
        true,
        None::<&str>,
    )?;
    let song = Submenu::with_items(
        handle,
        l("Song"),
        true,
        &[
            &follow,
            &song_loop,
            &pattern_loop,
            &PredefinedMenuItem::separator(handle)?,
            &video_load,
            &video_remove,
        ],
    )?;

    let matrix = MenuItem::with_id(
        handle,
        "instrument-matrix",
        l("Modulation Matrix"),
        true,
        Some("CmdOrCtrl+Alt+M"),
    )?;
    let params = MenuItem::with_id(
        handle,
        "instrument-params",
        l("Plugin Parameters…"),
        true,
        Some("CmdOrCtrl+Alt+P"),
    )?;
    let test = MenuItem::with_id(handle, "instrument-test", l("Test Note"), true, None::<&str>)?;
    let browser = MenuItem::with_id(
        handle,
        "plugin-browser",
        l("Plugin Browser…"),
        true,
        Some("CmdOrCtrl+P"),
    )?;
    let instrument = Submenu::with_items(
        handle,
        l("Instrument"),
        true,
        &[
            &matrix,
            &params,
            &test,
            &PredefinedMenuItem::separator(handle)?,
            &browser,
        ],
    )?;

    let guide = MenuItem::with_id(handle, "guide", l("Workflow Guide"), true, Some("F1"))?;
    let keymap = MenuItem::with_id(
        handle,
        "keymap",
        l("Keyboard & Manual"),
        true,
        Some("CmdOrCtrl+/"),
    )?;
    let help = Submenu::with_items(handle, l("Help"), true, &[&guide, &keymap])?;

    Menu::with_items(
        handle,
        &[
            &app_menu,
            &file,
            &edit,
            &view,
            &pattern,
            &song,
            &instrument,
            &help,
        ],
    )
}

/* -------------------------------------------------------------------- menu */

/// Replace the native menu bar with one in the page's chosen language. The page
/// sends its translated labels keyed by the English label; any label it does not
/// send stays English. Menu item ids do not change, so the same event handler
/// keeps routing every command to the page.
#[tauri::command]
fn set_menu_locale(
    app: tauri::AppHandle,
    labels: std::collections::HashMap<String, String>,
) -> Result<(), String> {
    let menu = build_menu_with(&app, &labels).map_err(|e| e.to_string())?;
    app.set_menu(menu).map_err(|e| e.to_string())?;
    Ok(())
}

/* ------------------------------------------------------------------- saving */

///
/// The page has no way to ask the system for a destination, and a browser
/// download puts a file where the user did not choose. The commands below are
/// the shell's side of saving: one native panel for the name and folder, then
/// the bytes in chunks, because a bounce is tens of megabytes and one IPC
/// message for all of it would sit in memory twice as a JSON array.
///
/// Base64 is decoded here rather than by a crate: it is twelve lines and saves
/// a dependency whose only job would be this loop.
fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    fn value(c: u8) -> Option<u8> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for &c in text.as_bytes() {
        // Padding carries no bits, and the page may wrap lines.
        if c == b'=' || c == b'\n' || c == b'\r' {
            continue;
        }
        let v = value(c).ok_or_else(|| format!("bad base64 byte {c}"))?;
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// Show the native save panel and return the chosen path, or `None` when the
/// user cancels. A typed name with no extension takes the first one offered, so
/// "My song" is written as "My song.json" and the app can open it again.
#[tauri::command]
async fn save_begin(
    default_name: String,
    filter_name: String,
    extensions: Vec<String>,
) -> Result<Option<String>, String> {
    let exts: Vec<&str> = extensions.iter().map(String::as_str).collect();
    let mut dialog = rfd::AsyncFileDialog::new().set_file_name(&default_name);
    if !exts.is_empty() {
        dialog = dialog.add_filter(&filter_name, &exts);
    }
    let Some(handle) = dialog.save_file().await else {
        return Ok(None);
    };
    let mut path = handle.path().to_path_buf();
    if path.extension().is_none() {
        if let Some(ext) = exts.first() {
            path.set_extension(ext);
        }
    }
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// The staging name a write uses: `<path>.part` beside the target. Chunks land
/// there, so a failed or interrupted write never truncates the file it is meant
/// to replace.
fn part_path(path: &str) -> std::path::PathBuf {
    let mut part = std::path::PathBuf::from(path);
    let name = part
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    part.set_file_name(format!("{name}.part"));
    part
}

/// Write one chunk into the staging file: the first truncates that, the rest
/// append. The destination is untouched until `save_end` commits.
#[tauri::command]
fn save_chunk(path: String, base64: String, append: bool) -> Result<(), String> {
    use std::io::Write;
    let bytes = decode_base64(&base64)?;
    let part = part_path(&path);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true);
    if append {
        opts.append(true);
    } else {
        opts.truncate(true);
    }
    let mut file = opts
        .open(&part)
        .map_err(|e| format!("{}: {e}", part.display()))?;
    file.write_all(&bytes)
        .map_err(|e| format!("{}: {e}", part.display()))
}

/// The folder a set of stems is written into: one panel for the whole set rather
/// than a save dialogue per track.
#[tauri::command]
async fn pick_folder() -> Result<Option<String>, String> {
    let Some(handle) = rfd::AsyncFileDialog::new().pick_folder().await else {
        return Ok(None);
    };
    Ok(Some(handle.path().to_string_lossy().into_owned()))
}

/// Pick a reference video. The project stores its path; the picture is decoded
/// by the webview from that file, never copied into the song.
#[tauri::command]
async fn pick_video(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let Some(handle) = rfd::AsyncFileDialog::new()
        .add_filter("Video", &["mp4", "mov", "m4v", "webm"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = handle.path().to_path_buf();
    // The picker is the grant: only a file the user chose may be served into
    // the webview. The page asks for the same grant when a project is reopened.
    let _ = app.asset_protocol_scope().allow_file(&path);
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Allow the video path saved in a project. The static asset scope stays empty:
/// a project can name a file anywhere, and this hands the protocol only that
/// one file rather than every file on the disk.
#[tauri::command]
fn allow_video(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let file = Path::new(&path);
    if !file.is_file() {
        return Err(format!("{path}: not a file"));
    }
    app.asset_protocol_scope()
        .allow_file(file)
        .map_err(|e| format!("{path}: {e}"))
}

/// Ask where a project is. The panel only names it; the page reads the bytes,
/// so an open never starts a second copy of the file alongside it.
#[tauri::command]
async fn open_begin() -> Result<Option<String>, String> {
    let Some(handle) = rfd::AsyncFileDialog::new()
        .add_filter("Daruma Project", &["drmi", "drma", "json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    Ok(Some(handle.path().to_string_lossy().into_owned()))
}

/// Read a project the user opened: one UTF-8 document with its samples inside.
/// The size ceiling is a guard against handing an arbitrary huge file to the
/// parser, not a property of the format.
#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > 512 * 1024 * 1024 {
        return Err(format!("{path}: larger than 512 MB"));
    }
    std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
}

/// Whether a file is already there. Save As asks before replacing one; the write
/// itself stages first, so the question has to be asked before the first chunk.
#[tauri::command]
fn path_exists(path: String) -> bool {
    std::path::Path::new(&path).exists()
}

/// Commit the staged write by moving it onto the target, then report the size on
/// disk so the page can say it wrote what it meant to. On POSIX the rename
/// replaces the old file atomically; Windows cannot rename over one, so it is
/// cleared first (the user has already confirmed the replacement there).
#[tauri::command]
fn save_end(path: String) -> Result<u64, String> {
    let part = part_path(&path);
    #[cfg(windows)]
    if std::path::Path::new(&path).exists() {
        std::fs::remove_file(&path).map_err(|e| format!("{path}: {e}"))?;
    }
    std::fs::rename(&part, &path).map_err(|e| format!("{path}: {e}"))?;
    std::fs::metadata(&path)
        .map(|m| m.len())
        .map_err(|e| format!("{path}: {e}"))
}

/// The Dock's two faces, baked in: the same 1024 px art the bundle icon is made
/// from, so the Dock cannot end up showing a different doll from Finder, and a
/// runtime face change never depends on a file having been installed beside the
/// binary.
const DOCK_IDLE: &[u8] = include_bytes!("../../brand/png/daruma-icon-idle-1024.png");
const DOCK_ACHIEVED: &[u8] = include_bytes!("../../brand/png/daruma-icon-achieved-1024.png");

/// Paint a face into the Dock. macOS keeps the Dock tile's image on NSApp, and
/// this is the call that writes it — the one Tauri itself uses for the
/// development icon. `set_icon` on a window is not this: a macOS window has no
/// icon, so the window call would leave the Dock unchanged.
#[cfg(target_os = "macos")]
fn set_dock_face(bytes: &[u8]) -> Result<(), String> {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(thread) = MainThreadMarker::new() else {
        return Err("dock icon: not on the main thread".into());
    };
    let data = NSData::with_bytes(bytes);
    let image = NSImage::initWithData(NSImage::alloc(), &data)
        .ok_or("dock icon: the art is not a readable png")?;
    let app = NSApplication::sharedApplication(thread);
    unsafe { app.setApplicationIconImage(Some(&image)) };
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn set_dock_face(_bytes: &[u8]) -> Result<(), String> {
    // A Dock is macOS' own; elsewhere the bundle icon stays what the system drew.
    Ok(())
}

/// Wear the doll's state in the Dock: one eye while a goal is open, both once a
/// write has landed and the sheet is still showing it. Anything but "achieved"
/// is the resting face, so a stale state can never leave two eyes up.
///
/// The paint happens on the main thread, where AppKit requires it; the command
/// itself is free to be called from the page.
#[tauri::command]
fn dock_face(app: tauri::AppHandle, state: String) -> Result<(), String> {
    let art = if state == "achieved" {
        DOCK_ACHIEVED
    } else {
        DOCK_IDLE
    };
    app.run_on_main_thread(move || {
        if let Err(e) = set_dock_face(art) {
            eprintln!("[daruma] {e}");
        }
    })
    .map_err(|e| format!("dock icon: {e}"))
}

/// The baked-in faces are checked, not assumed: the Dock is painted from these
/// bytes, so a renamed or undersized file has to fail here rather than show up as
/// a missing Dock icon.
#[cfg(test)]
mod dock_tests {
    #[test]
    fn both_faces_are_the_1024_icon_art() {
        for (name, art) in [
            ("idle", super::DOCK_IDLE),
            ("achieved", super::DOCK_ACHIEVED),
        ] {
            assert!(
                art.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]),
                "{name} is not a png"
            );
            let width = u32::from_be_bytes([art[16], art[17], art[18], art[19]]);
            let height = u32::from_be_bytes([art[20], art[21], art[22], art[23]]);
            assert_eq!(
                (width, height),
                (1024, 1024),
                "{name} is {width}x{height}; the Dock wants the 1024 px icon art"
            );
        }
    }
}

/// Projects handed to the app by Finder. The open event can arrive before the
/// page has loaded, so paths wait here until the page asks for them.
struct OpenQueue {
    pending: Mutex<Vec<String>>,
}

/// Take the paths Finder handed over while the page was not listening.
#[tauri::command]
fn take_open_files(state: tauri::State<'_, OpenQueue>) -> Vec<String> {
    std::mem::take(&mut *state.pending.lock().unwrap())
}

/// Close, minimize or zoom the main window from the themed titlebar. The
/// system buttons are hidden on macOS, so these are the window's controls.
#[tauri::command]
fn window_control(window: tauri::WebviewWindow, action: String) -> Result<bool, String> {
    match action.as_str() {
        "state" => window.is_maximized().map_err(|e| e.to_string()),
        "close" => {
            window.close().map_err(|e| e.to_string())?;
            Ok(false)
        }
        "minimize" => {
            window.minimize().map_err(|e| e.to_string())?;
            Ok(false)
        }
        "zoom" => {
            let maximized = window.is_maximized().map_err(|e| e.to_string())?;
            if maximized {
                window.unmaximize().map_err(|e| e.to_string())?;
            } else {
                window.maximize().map_err(|e| e.to_string())?;
            }
            Ok(!maximized)
        }
        _ => Err(format!("unknown window action: {action}")),
    }
}

/// The page draws its own rounded-square lights over the titled overlay. Hide
/// the AppKit buttons underneath so the two sets cannot appear together.
#[cfg(target_os = "macos")]
#[allow(non_upper_case_globals)]
fn hide_native_traffic_lights(window: &tauri::WebviewWindow) {
    use objc2_app_kit::{NSWindow, NSWindowButton};

    let Ok(ptr) = window.ns_window() else { return };
    if ptr.is_null() {
        return;
    }
    let ns_window = unsafe { &*(ptr as *mut NSWindow) };
    let mut hidden = 0;
    for button in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = ns_window.standardWindowButton(button) {
            button.setHidden(true);
            hidden += 1;
        }
    }
    note(&format!("native traffic lights hidden: {hidden}/3"));
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            set_menu_locale,
            save_begin,
            save_chunk,
            save_end,
            pick_folder,
            pick_video,
            allow_video,
            path_exists,
            open_begin,
            read_text_file,
            take_open_files,
            dock_face,
            window_control,
            host_arch
        ])
        .menu(build_menu)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.eval(&format!("window.darumaMenu && window.darumaMenu('{id}')"));
            }
        })
        .setup(|app| {
            // Linux remembers the last chosen audio host across launches. If
            // that saved Wine host cannot start now (Wine or the Windows host
            // was removed), fall back to the native Linux host for this launch
            // and keep the saved choice for when it can run again. macOS still
            // starts native every time: Rosetta is per session (see `host_arch`).
            #[cfg(target_os = "linux")]
            let (child, wine) = {
                let mut wine = load_host_choice();
                let mut child = spawn_host(false, false, wine);
                if child.is_none() && wine && !host_is_listening() {
                    note("the saved Wine audio host could not start — starting the Linux host instead");
                    wine = false;
                    // Append to the first attempt's log so the note above survives.
                    child = spawn_host(true, false, false);
                }
                (child, wine)
            };
            #[cfg(not(target_os = "linux"))]
            let (child, wine) = (spawn_host(false, false, false), false);
            app.manage(HostState {
                child: Mutex::new(child),
                spawned_at: Mutex::new(Instant::now()),
                restarts: AtomicU32::new(0),
                shutting_down: AtomicBool::new(false),
                intel: AtomicBool::new(false),
                wine: AtomicBool::new(wine),
                relaunching: AtomicBool::new(false),
            });
            supervise(app.handle().clone());
            // Windows hands a file association over as argv, not as an Apple
            // event; queue real paths the same way so `take_open_files` has one
            // source on both platforms.
            let initial: Vec<String> = std::env::args()
                .skip(1)
                .filter(|arg| Path::new(arg).is_file())
                .collect();
            app.manage(OpenQueue {
                pending: Mutex::new(initial),
            });
            #[cfg(target_os = "macos")]
            if let Some(window) = app.get_webview_window("main") {
                hide_native_traffic_lights(&window);
            }
            // The bundle wears the closed face — a daruma as it is bought. An
            // open app is a goal in progress, so the Dock lights the first eye
            // until a write paints the second one.
            let handle = app.handle().clone();
            let _ = handle.run_on_main_thread(|| {
                if let Err(e) = set_dock_face(DOCK_IDLE) {
                    eprintln!("[daruma] dock icon: {e}");
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build Daruma Tauri")
        .run(|handle, event| {
            // Finder opening a .drmi: queue the path before waking the page, so
            // a launch-time open is not lost to the page still loading.
            #[cfg(target_os = "macos")]
            {
                if let tauri::RunEvent::Opened { urls } = &event {
                    if let Some(queue) = handle.try_state::<OpenQueue>() {
                        let mut pending = queue.pending.lock().unwrap();
                        for url in urls {
                            if let Ok(path) = url.to_file_path() {
                                pending.push(path.to_string_lossy().into_owned());
                            }
                        }
                    }
                    if let Some(win) = handle.get_webview_window("main") {
                        let _ = win.eval("window.darumaOpenFiles && window.darumaOpenFiles()");
                    }
                }
            }
            if let (tauri::RunEvent::Exit, Some(state)) = (event, handle.try_state::<HostState>()) {
                // Set first: a supervisor that was already awake must not bring
                // the host back while the exit is being completed.
                state.shutting_down.store(true, Ordering::Relaxed);
                if let Some(mut child) = state.child.lock().unwrap().take() {
                    stop_host(&mut child);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::decode_base64;

    /// The Intel host is only started when the sidecar really has the slice:
    /// `arch` would otherwise fail on launch, and the app would sit mute.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_intel_check_reads_the_binary() {
        use super::intel_ready;
        // A system binary ships with both slices, so the check accepts it.
        assert!(intel_ready(std::path::Path::new("/bin/cat")).is_ok());
        assert!(intel_ready(std::path::Path::new("/no/such/host")).is_err());
        // The test binary itself is this Mac's own architecture only; a host
        // like it must be refused rather than tried. (A universal runner
        // cannot show the refusal, so it is skipped there.)
        let exe = std::env::current_exe().unwrap();
        let out = std::process::Command::new("/usr/bin/lipo")
            .arg("-archs")
            .arg(&exe)
            .output()
            .unwrap();
        if !String::from_utf8_lossy(&out.stdout).contains("x86_64") {
            assert!(intel_ready(&exe).is_err());
        }
    }

    #[test]
    fn base64_decodes_a_known_string() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_base64("").unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn host_choice_round_trips_through_a_file() {
        use super::{read_host_choice, write_host_choice};
        let path = std::env::temp_dir().join(format!(
            "daruma-host-choice-test-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        assert!(!read_host_choice(&path), "a missing file means the Linux host");
        write_host_choice(&path, true).unwrap();
        assert!(read_host_choice(&path));
        write_host_choice(&path, false).unwrap();
        assert!(!read_host_choice(&path));
        let _ = std::fs::remove_file(&path);
    }

    /// The chunks the page sends land in one file, and the size it is told is
    /// the size on disk: the second chunk appends rather than replacing.
    #[test]
    fn chunks_append_to_one_file() {
        use super::{part_path, save_chunk, save_end};
        let path = std::env::temp_dir().join(format!("daruma-save-test-{}.bin", std::process::id()));
        let text = path.to_string_lossy().into_owned();
        save_chunk(text.clone(), "aGVs".into(), false).unwrap();
        save_chunk(text.clone(), "bG8=".into(), true).unwrap();
        // Nothing is at the destination until the write is committed.
        assert!(!path.exists());
        assert!(part_path(&text).exists());
        assert_eq!(save_end(text.clone()).unwrap(), 5);
        assert_eq!(std::fs::read(&path).unwrap(), b"hello");
        assert!(!part_path(&text).exists(), "the staging file is gone");
        let _ = std::fs::remove_file(&path);
    }

    /// Committing over a file that is already there replaces it. The rename
    /// does that on POSIX; Windows cannot rename onto an existing file, so its
    /// branch removes the old one first. Both paths land here.
    #[test]
    fn save_end_replaces_an_existing_file() {
        use super::{save_chunk, save_end};
        let path = std::env::temp_dir().join(format!(
            "daruma-replace-test-{}.json",
            std::process::id()
        ));
        let text = path.to_string_lossy().into_owned();
        std::fs::write(&path, b"old project").unwrap();
        save_chunk(text.clone(), "bmV3IHByb2plY3Q=".into(), false).unwrap();
        assert_eq!(save_end(text.clone()).unwrap(), 11);
        assert_eq!(std::fs::read(&path).unwrap(), b"new project");
        let _ = std::fs::remove_file(&path);
    }

    /// A write that never commits leaves the file it would have replaced
    /// exactly as it was: the whole point of staging the chunks.
    #[test]
    fn an_uncommitted_write_keeps_the_old_file() {
        use super::{part_path, save_chunk};
        let path = std::env::temp_dir().join(format!(
            "daruma-atomic-test-{}.json",
            std::process::id()
        ));
        let text = path.to_string_lossy().into_owned();
        std::fs::write(&path, b"old project").unwrap();
        save_chunk(text.clone(), "bmV3IHByb2plY3Q=".into(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"old project");
        assert!(part_path(&text).exists());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(part_path(&text));
    }

    /// The project document type is the one the app saves and Finder opens: the
    /// source plist and the Tauri config have to name the same extension and MIME.
    #[test]
    fn project_document_type_is_drmi() {
        let plist = include_str!("../Info.plist");
        assert!(plist.contains("<string>drmi</string>"));
        assert!(plist.contains("application/x-daruma-project"));
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains("\"drmi\""));
        assert!(conf.contains("application/x-daruma-project"));
    }

    /// Every byte value survives the page's encoding, including the padding of
    /// one- and two-byte tails, which is where a hand-written decoder breaks.
    #[test]
    fn base64_decodes_every_byte() {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let all: Vec<u8> = (0u8..=255).collect();
        let mut text = String::new();
        for chunk in all.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i < chunk.len() + 1 {
                    text.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    text.push('=');
                }
            }
        }
        assert_eq!(decode_base64(&text).unwrap(), all);
    }
}
