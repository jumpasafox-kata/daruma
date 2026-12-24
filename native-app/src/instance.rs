//! One running window and the file-open hand-off.
//!
//! `edo-host` holds one set of instrument and insert plugin slots. Two
//! `daruma-native` windows would both sync their songs to that one host, and
//! the second window's chains and plugins would replace the first window's.
//! So Daruma Native runs one window: a second launch with `--open FILE`, or
//! the bundle launcher receiving a document from Finder, hands the path to
//! the window that is already open and does not start another one.
//!
//! The open window binds a loopback listener on an ephemeral port and writes
//! its port and a token into `daruma-native-open.json` while holding an
//! exclusive lock on that file. The operating system releases the lock when
//! the window exits, so a leftover file never blocks the next launch.
//! `scripts/daruma-native-launcher.m` reads the same file and sends the same
//! JSON request.

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Runtime file with the open window's port and token. The bundle launcher
/// reads this name under `NSCachesDirectory/daruma-native`; keep both sides
/// in step.
pub(crate) const ENDPOINT_FILE: &str = "daruma-native-open.json";

/// How long a second launch waits for a window that is still starting to
/// register its endpoint.
const WAIT_FOR_ENDPOINT: Duration = Duration::from_millis(3000);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const IO_TIMEOUT: Duration = Duration::from_millis(800);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Endpoint {
    pid: u32,
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Request {
    token: String,
    open: Option<String>,
}

/// Paths sent by the bundle launcher or another launch, waiting for the UI
/// thread to open them.
#[derive(Clone, Default)]
pub(crate) struct OpenInbox {
    inner: Arc<InboxInner>,
}

#[derive(Default)]
struct InboxInner {
    paths: Mutex<Vec<PathBuf>>,
    ctx: Mutex<Option<egui::Context>>,
}

impl OpenInbox {
    /// Let the listener wake the UI thread when a path arrives.
    pub(crate) fn attach(&self, ctx: &egui::Context) {
        if let Ok(mut slot) = self.inner.ctx.lock() {
            *slot = Some(ctx.clone());
        }
    }

    fn push(&self, path: PathBuf) {
        if let Ok(mut q) = self.inner.paths.lock() {
            q.push(path);
        }
        let ctx = self.inner.ctx.lock().ok().and_then(|c| c.clone());
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    }

    /// Paths received since the last call, oldest first.
    pub(crate) fn take(&self) -> Vec<PathBuf> {
        self.inner
            .paths
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }
}

/// What starting this process found.
pub(crate) enum Claim {
    /// A window is already open and received the request (when there was a
    /// path). This process exits without opening a window or touching the host.
    Forwarded,
    /// Another window holds the single-window lock but did not take the
    /// request in time. This process must not open a second window.
    Failed,
    /// No other window is open. This process is the one window, and paths
    /// sent later collect in the inbox.
    Primary(OpenInbox),
}

/// Ask to become the one running window, handing `open` to a window that is
/// already open. When this process becomes the primary, `open` is left for
/// the caller to load; it is not queued into the inbox.
pub(crate) fn claim(open: Option<&Path>) -> Claim {
    claim_at(&default_endpoint_path(), open, WAIT_FOR_ENDPOINT)
}

/// The lock file sits beside the endpoint JSON. Windows byte-range locks block
/// reads from other handles, so the window lock must not cover the endpoint
/// file that second launches read.
fn lock_path(endpoint_path: &Path) -> PathBuf {
    let mut name = endpoint_path.as_os_str().to_os_string();
    name.push(".lock");
    PathBuf::from(name)
}

fn claim_at(endpoint_path: &Path, open: Option<&Path>, wait: Duration) -> Claim {
    let inbox = OpenInbox::default();
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path(endpoint_path));
    let file = match file {
        Ok(f) => f,
        Err(e) => {
            eprintln!(
                "daruma-native: single-window file unavailable ({e}); continuing without it"
            );
            return Claim::Primary(inbox);
        }
    };
    match file.try_lock() {
        Ok(()) => match become_primary(file, endpoint_path, &inbox) {
            Ok(()) => Claim::Primary(inbox),
            Err(e) => {
                eprintln!(
                    "daruma-native: single-window listener unavailable ({e}); continuing without it"
                );
                Claim::Primary(inbox)
            }
        },
        Err(TryLockError::WouldBlock) => {
            if forward_when_ready(endpoint_path, open, wait) {
                Claim::Forwarded
            } else {
                eprintln!(
                    "daruma-native: another window is open but did not answer; close it or try again"
                );
                Claim::Failed
            }
        }
        Err(TryLockError::Error(e)) => {
            eprintln!("daruma-native: single-window lock failed ({e}); continuing without it");
            Claim::Primary(inbox)
        }
    }
}

/// Bind the listener, publish the endpoint, and serve open requests on a
/// background thread. The locked file handle moves into the thread, so the
/// single-window lock stays held for as long as the process runs.
fn become_primary(lock: File, endpoint_path: &Path, inbox: &OpenInbox) -> std::io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let endpoint = Endpoint {
        pid: std::process::id(),
        port,
        token: new_token(),
    };
    let json = serde_json::to_vec(&endpoint)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(endpoint_path)?;
    file.write_all(&json)?;
    file.flush()?;
    drop(file);
    let inbox = inbox.clone();
    std::thread::Builder::new()
        .name("daruma-open-ipc".into())
        .spawn(move || {
            let _lock = lock;
            accept_requests(listener, endpoint, inbox);
        })?;
    Ok(())
}

fn accept_requests(listener: TcpListener, endpoint: Endpoint, inbox: OpenInbox) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        let _ = handle_request(stream, &endpoint, &inbox);
    }
}

fn handle_request(
    mut stream: TcpStream,
    endpoint: &Endpoint,
    inbox: &OpenInbox,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut line = String::new();
    {
        let reader = BufReader::new(stream.try_clone()?);
        let mut limited = reader.take(64 * 1024);
        limited.read_line(&mut line)?;
    }
    let accepted = match serde_json::from_str::<Request>(line.trim_end()) {
        Ok(req) if req.token == endpoint.token => {
            if let Some(path) = req.open.filter(|p| !p.is_empty()) {
                inbox.push(PathBuf::from(path));
            }
            true
        }
        _ => false,
    };
    let reply: &[u8] = if accepted {
        b"{\"ok\":true}\n"
    } else {
        b"{\"ok\":false}\n"
    };
    stream.write_all(reply)?;
    stream.flush()
}

/// Keep asking the registered endpoint until it takes the request or `wait`
/// runs out. A window that has just started may not have written its port yet.
fn forward_when_ready(endpoint_path: &Path, open: Option<&Path>, wait: Duration) -> bool {
    let deadline = Instant::now() + wait;
    loop {
        if let Some(endpoint) = read_endpoint(endpoint_path) {
            if try_forward(&endpoint, open) {
                return true;
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn read_endpoint(path: &Path) -> Option<Endpoint> {
    let text = std::fs::read_to_string(path).ok()?;
    let endpoint: Endpoint = serde_json::from_str(text.trim()).ok()?;
    if endpoint.port == 0 || endpoint.token.is_empty() {
        return None;
    }
    Some(endpoint)
}

fn try_forward(endpoint: &Endpoint, open: Option<&Path>) -> bool {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let request = Request {
        token: endpoint.token.clone(),
        // Resolve against the sender's working directory: the open window may
        // have been started somewhere else.
        open: open.map(|p| {
            let full = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
            full.to_string_lossy().into_owned()
        }),
    };
    let Ok(mut line) = serde_json::to_string(&request) else {
        return false;
    };
    line.push('\n');
    if stream.write_all(line.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }
    let mut reply = Vec::new();
    let mut buf = [0u8; 64];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                reply.extend_from_slice(&buf[..n]);
                if reply.contains(&b'\n') || reply.len() >= 512 {
                    break;
                }
            }
            Err(_) => return false,
        }
    }
    let Ok(text) = std::str::from_utf8(&reply) else {
        return false;
    };
    match serde_json::from_str::<serde_json::Value>(text.trim()) {
        Ok(v) => v.get("ok").and_then(|ok| ok.as_bool()) == Some(true),
        Err(_) => false,
    }
}

fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    if let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) {
        h.write_u128(elapsed.as_nanos());
    }
    format!("{:016x}", h.finish())
}

/// Per-user runtime folder for the endpoint file.
#[cfg(target_os = "macos")]
fn app_cache_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join("Library/Caches/daruma-native"))
}

#[cfg(windows)]
fn app_cache_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("daruma-native"))
}

#[cfg(target_os = "linux")]
fn app_cache_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir).join("daruma-native"));
    }
    std::env::var_os("XDG_CACHE_HOME")
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("daruma-native"))
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(|h| PathBuf::from(h).join(".cache/daruma-native"))
        })
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn app_cache_dir() -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
extern "C" {
    fn getuid() -> u32;
}

fn fallback_endpoint_path() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        // /tmp is shared between users; the uid keeps each user's file apart.
        let uid = unsafe { getuid() };
        return std::env::temp_dir().join(format!("{ENDPOINT_FILE}-{uid}"));
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::env::temp_dir().join(ENDPOINT_FILE)
    }
}

fn default_endpoint_path() -> PathBuf {
    if let Some(dir) = app_cache_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir.join(ENDPOINT_FILE);
        }
    }
    fallback_endpoint_path()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn test_endpoint(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "daruma-open-test-{}-{}-{name}.json",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn wait_for_paths(inbox: &OpenInbox, wanted: &[PathBuf], timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut seen: Vec<PathBuf> = Vec::new();
        loop {
            seen.extend(inbox.take());
            if wanted.iter().all(|w| seen.iter().any(|p| p == w)) {
                return true;
            }
            if Instant::now() >= deadline {
                eprintln!("wanted {wanted:?}, saw {seen:?}");
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    const TEST_WAIT: Duration = Duration::from_secs(1);

    fn primary(endpoint: &Path) -> OpenInbox {
        match claim_at(endpoint, None, TEST_WAIT) {
            Claim::Primary(inbox) => inbox,
            _ => panic!("expected to become the primary window"),
        }
    }

    fn absolute(path: PathBuf) -> PathBuf {
        std::path::absolute(&path).unwrap_or(path)
    }

    #[test]
    fn second_launch_hands_the_path_to_the_open_window() {
        let endpoint = test_endpoint("forward");
        let inbox = primary(&endpoint);

        // The first launch ignores its own open path here; main loads it.
        let first = absolute(std::env::temp_dir().join("first.drmi"));
        assert!(matches!(
            claim_at(&endpoint, Some(&first), TEST_WAIT),
            Claim::Forwarded
        ));
        assert!(wait_for_paths(
            &inbox,
            &[first],
            Duration::from_secs(1)
        ));

        // Spaces and non-ASCII characters survive the JSON request.
        let take = absolute(std::env::temp_dir().join("song µ take two.drmi"));
        assert!(matches!(
            claim_at(&endpoint, Some(&take), TEST_WAIT),
            Claim::Forwarded
        ));
        assert!(wait_for_paths(
            &inbox,
            &[take],
            Duration::from_secs(1)
        ));

        // A second launch with no file leaves the window alone and exits too.
        assert!(matches!(
            claim_at(&endpoint, None, TEST_WAIT),
            Claim::Forwarded
        ));
        std::thread::sleep(Duration::from_millis(80));
        assert!(inbox.take().is_empty());
    }

    #[test]
    fn relative_open_path_is_made_absolute_before_forwarding() {
        let endpoint = test_endpoint("relative");
        let inbox = primary(&endpoint);
        assert!(matches!(
            claim_at(&endpoint, Some(Path::new("song.drmi")), TEST_WAIT),
            Claim::Forwarded
        ));
        let wanted = std::path::absolute(Path::new("song.drmi"))
            .unwrap_or_else(|_| std::env::current_dir().unwrap().join("song.drmi"));
        assert!(wait_for_paths(
            &inbox,
            &[wanted],
            Duration::from_secs(1)
        ));
    }

    #[test]
    fn a_window_that_does_not_answer_fails_the_forward() {
        let endpoint = test_endpoint("no-answer");
        let holder = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path(&endpoint))
            .unwrap();
        holder.try_lock().unwrap();
        let claim = claim_at(
            &endpoint,
            Some(Path::new("/tmp/dropped.drmi")),
            Duration::from_millis(60),
        );
        assert!(matches!(claim, Claim::Failed));
    }

    #[test]
    fn leftover_endpoint_from_a_closed_window_is_replaced() {
        let endpoint = test_endpoint("stale");
        std::fs::write(
            &endpoint,
            r#"{"pid":1,"port":1,"token":"left-over"}"#,
        )
        .unwrap();
        let inbox = primary(&endpoint);
        let registered = read_endpoint(&endpoint).expect("new endpoint registered");
        assert_ne!(registered.token, "left-over");
        assert_ne!(registered.port, 0);

        let next = absolute(std::env::temp_dir().join("next.drmi"));
        assert!(matches!(
            claim_at(&endpoint, Some(&next), TEST_WAIT),
            Claim::Forwarded
        ));
        assert!(wait_for_paths(
            &inbox,
            &[next],
            Duration::from_secs(1)
        ));
    }

    #[test]
    fn a_wrong_token_does_not_queue_a_path() {
        let endpoint = test_endpoint("token");
        let inbox = primary(&endpoint);
        let good = read_endpoint(&endpoint).unwrap();
        let mut bad = good.clone();
        bad.token = "not-the-token".into();
        let sneaky = absolute(std::env::temp_dir().join("sneaky.drmi"));
        assert!(!try_forward(&bad, Some(&sneaky)));
        std::thread::sleep(Duration::from_millis(80));
        assert!(inbox.take().is_empty());

        // The real endpoint still works.
        let real = absolute(std::env::temp_dir().join("real.drmi"));
        assert!(try_forward(&good, Some(&real)));
        assert!(wait_for_paths(
            &inbox,
            &[real],
            Duration::from_secs(1)
        ));
    }

    #[test]
    fn endpoint_name_matches_the_bundle_launcher() {
        assert_eq!(ENDPOINT_FILE, "daruma-native-open.json");
    }
}
