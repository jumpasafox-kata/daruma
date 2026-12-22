//! PulseAudio output for the Linux host.
//!
//! PipeWire provides the same protocol through `pipewire-pulse`, so one path
//! covers both sound servers a Linux desktop runs. The stream asks for 48 kHz
//! stereo float; the server does any device conversion, so the engine keeps the
//! same rate it uses on macOS and Windows.
//!
//! `libpulse-simple` is loaded at runtime. A missing library or missing server
//! then gives a useful message instead of making the host fail to start with a
//! dynamic-linker error. A Flatpak exposes the server socket with
//! `--socket=pulseaudio`; a snap uses the `audio-playback` interface.

use daruma_platform::dylib::Dso;
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

type PaSimple = c_void;

const PA_STREAM_PLAYBACK: c_int = 1;
#[cfg(target_endian = "little")]
const PA_SAMPLE_FLOAT32: c_int = 5;
#[cfg(target_endian = "big")]
const PA_SAMPLE_FLOAT32: c_int = 6;

const BLOCK_FRAMES: usize = 480;

#[repr(C)]
struct PaSampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

#[repr(C)]
struct PaBufferAttr {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

type PaSimpleNew = unsafe extern "C" fn(
    server: *const c_char,
    name: *const c_char,
    dir: c_int,
    dev: *const c_char,
    stream_name: *const c_char,
    ss: *const PaSampleSpec,
    map: *const c_void,
    attr: *const PaBufferAttr,
    error: *mut c_int,
) -> *mut PaSimple;
type PaSimpleWrite = unsafe extern "C" fn(
    s: *mut PaSimple,
    data: *const c_void,
    bytes: usize,
    error: *mut c_int,
) -> c_int;
type PaSimpleFree = unsafe extern "C" fn(s: *mut PaSimple);

struct Api {
    _lib: Dso,
    new: PaSimpleNew,
    write: PaSimpleWrite,
    free: PaSimpleFree,
}

impl Api {
    fn load() -> Result<Api, String> {
        let lib = Dso::open(Path::new("libpulse-simple.so.0"))
            .or_else(|_| Dso::open(Path::new("libpulse-simple.so")))
            .map_err(|e| {
                format!(
                    "PulseAudio/PipeWire output library is missing ({e}); install libpulse-simple"
                )
            })?;
        let new = symbol(&lib, "pa_simple_new")?;
        let write = symbol(&lib, "pa_simple_write")?;
        let free = symbol(&lib, "pa_simple_free")?;
        Ok(Api {
            _lib: lib,
            new,
            write,
            free,
        })
    }
}

fn symbol<T: Copy>(lib: &Dso, name: &str) -> Result<T, String> {
    let ptr = lib.sym(name);
    if ptr.is_null() {
        return Err(format!("libpulse-simple is missing {name}"));
    }
    // Every function pointer has the same representation as a data pointer on
    // the Linux targets this host builds for.
    Ok(unsafe { std::mem::transmute_copy(&ptr) })
}

/// Fills one block of audio: one slice per channel, interleaved by the stream.
pub type RenderFn = fn(*mut c_void, &mut [f32], &mut [f32]);

/// A running output stream. Dropping it stops and joins the render thread.
pub struct Stream {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Stream {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Copy the raw context pointer into the thread. The host keeps the engine
/// alive until `Stream::stop` has joined; that is the only rule.
struct Ctx(*mut c_void);
unsafe impl Send for Ctx {}

/// Open the default PulseAudio/PipeWire sink and start rendering on a thread of
/// its own. The sample rate is the engine's rate; the server resamples.
pub fn start(sample_rate: u32, render: RenderFn, context: *mut c_void) -> Result<Stream, String> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let stop = stop.clone();
        let ctx = Ctx(context);
        std::thread::Builder::new()
            .name("edo-pulse".into())
            .spawn(move || audio_thread(sample_rate, render, ctx, stop, ready_tx))
            .map_err(|e| format!("PulseAudio thread: {e}"))?
    };
    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(Stream {
            stop,
            thread: Some(thread),
        }),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            // Do not leave a detached thread holding the device.
            stop.store(true, Ordering::SeqCst);
            let _ = thread.join();
            Err("PulseAudio did not start in time".into())
        }
    }
}

fn audio_thread(
    sample_rate: u32,
    render: RenderFn,
    ctx: Ctx,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) {
    let api = match Api::load() {
        Ok(api) => api,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let app = CString::new("Daruma").unwrap();
    let stream_name = CString::new("Daruma output").unwrap();
    let spec = PaSampleSpec {
        format: PA_SAMPLE_FLOAT32,
        rate: sample_rate,
        channels: 2,
    };
    // 20 ms target buffer: enough to ride out a scheduling hiccup, short
    // enough that a knob move is heard while it is turned.
    let target = (sample_rate as u32 * 2 * 4) / 50;
    let attr = PaBufferAttr {
        maxlength: u32::MAX,
        tlength: target,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: 0,
    };
    let mut error = 0i32;
    let simple = unsafe {
        (api.new)(
            std::ptr::null(),
            app.as_ptr(),
            PA_STREAM_PLAYBACK,
            std::ptr::null(),
            stream_name.as_ptr(),
            &spec,
            std::ptr::null(),
            &attr,
            &mut error,
        )
    };
    if simple.is_null() {
        let _ = ready.send(Err(format!(
            "PulseAudio/PipeWire output unavailable (pa_simple_new error {error}); is PipeWire or PulseAudio running?"
        )));
        return;
    }
    if ready.send(Ok(())).is_err() {
        unsafe {
            (api.free)(simple);
        }
        return;
    }
    println!(
        "[edo-host] audio output: PulseAudio protocol at {sample_rate} Hz stereo (PipeWire's pipewire-pulse uses the same socket)"
    );

    let mut left = vec![0.0f32; BLOCK_FRAMES];
    let mut right = vec![0.0f32; BLOCK_FRAMES];
    let mut interleaved = vec![0.0f32; BLOCK_FRAMES * 2];
    while !stop.load(Ordering::SeqCst) {
        left.fill(0.0);
        right.fill(0.0);
        render(ctx.0, &mut left, &mut right);
        for i in 0..BLOCK_FRAMES {
            interleaved[2 * i] = left[i];
            interleaved[2 * i + 1] = right[i];
        }
        let bytes = interleaved.len() * std::mem::size_of::<f32>();
        let mut err = 0i32;
        let result = unsafe {
            (api.write)(
                simple,
                interleaved.as_ptr() as *const c_void,
                bytes,
                &mut err,
            )
        };
        if result != 0 {
            eprintln!("[edo-host] PulseAudio write failed (error {err}); output stopped");
            break;
        }
    }
    unsafe {
        (api.free)(simple);
    }
}
