//! WASAPI output for the Windows host.
//!
//! Shared-mode WASAPI, event driven: Windows tells us when it wants the next
//! block, and the engine fills it. The stream asks for 48 kHz stereo float and
//! lets Windows convert; that is what `AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM`
//! does, so the host never has to resample and the engine keeps one rate.
//!
//! COM is driven by hand, like the CoreAudio side: the vtable order below is
//! the order in `mmdeviceapi.h` and `audioclient.h`, and a wrong slot is a call
//! into the wrong function. The audio thread owns the interfaces and does the
//! cleanup, so a stop joins it and nothing is released twice.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

type Hresult = i32;

/// Fills one block of audio: `left` and `right` have the same length, one slice
/// per channel, and are what the device plays.
pub type RenderFn = fn(*mut c_void, &mut [f32], &mut [f32]);

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_MMDEVICEENUMERATOR: Guid = Guid {
    data1: 0xBCDE_0395,
    data2: 0xE52F,
    data3: 0x467C,
    data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
};
const IID_IMMDEVICEENUMERATOR: Guid = Guid {
    data1: 0xA956_64D2,
    data2: 0x9614,
    data3: 0x4F35,
    data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
};
const IID_IAUDIOCLIENT: Guid = Guid {
    data1: 0x1CB9_AD4C,
    data2: 0xDBFA,
    data3: 0x4C32,
    data4: [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2],
};
const IID_IAUDIORENDERCLIENT: Guid = Guid {
    data1: 0xF294_ACFC,
    data2: 0x3146,
    data3: 0x4483,
    data4: [0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2],
};
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = Guid {
    data1: 0x0000_0003,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

const CLSCTX_ALL: u32 = 0x17;
const COINIT_MULTITHREADED: u32 = 0x0;
const ERENDER: u32 = 0;
const ECONSOLE: u32 = 0;

const SHAREMODE_SHARED: u32 = 0;
const STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;
const STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
const STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;

const WAIT_OBJECT_0: u32 = 0;
/// 20 ms of buffer: enough that a scheduling hiccup does not crackle, short
/// enough that a knob move is heard when it is turned.
const BUFFER_HNS: i64 = 200_000;

#[repr(C)]
struct WaveFormatEx {
    format_tag: u16,
    channels: u16,
    samples_per_sec: u32,
    avg_bytes_per_sec: u32,
    block_align: u16,
    bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C)]
struct WaveFormatExtensible {
    format: WaveFormatEx,
    valid_bits: u16,
    channel_mask: u32,
    sub_format: Guid,
}

impl WaveFormatExtensible {
    fn float_stereo(sample_rate: u32) -> Self {
        Self {
            format: WaveFormatEx {
                format_tag: 0xFFFE, // WAVE_FORMAT_EXTENSIBLE
                channels: 2,
                samples_per_sec: sample_rate,
                avg_bytes_per_sec: sample_rate * 2 * 4,
                block_align: 8,
                bits_per_sample: 32,
                cb_size: 22,
            },
            valid_bits: 32,
            // Front left and front right.
            channel_mask: 0x3,
            sub_format: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
        }
    }
}

/* ----------------------------------------------------------------- the COM */

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

unsafe fn release(object: *mut c_void) {
    if object.is_null() {
        return;
    }
    let vtbl = *(object as *mut *const IUnknownVtbl);
    ((*vtbl).release)(object);
}

#[repr(C)]
struct IMMDeviceEnumerator {
    vtbl: *const IMMDeviceEnumeratorVtbl,
}

#[repr(C)]
struct IMMDeviceEnumeratorVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    enum_audio_endpoints:
        unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> Hresult,
    get_default_audio_endpoint:
        unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut IMMDevice) -> Hresult,
    get_device: unsafe extern "system" fn(*mut c_void, *const u16, *mut *mut IMMDevice) -> Hresult,
    register_endpoint_notification_callback:
        unsafe extern "system" fn(*mut c_void, *mut c_void, i32) -> Hresult,
    unregister_endpoint_notification_callback:
        unsafe extern "system" fn(*mut c_void, *mut c_void) -> Hresult,
}

#[repr(C)]
struct IMMDevice {
    vtbl: *const IMMDeviceVtbl,
}

#[repr(C)]
struct IMMDeviceVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    activate:
        unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> Hresult,
    open_property_store: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult,
    get_id: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> Hresult,
    get_state: unsafe extern "system" fn(*mut c_void, *mut u32) -> Hresult,
}

#[repr(C)]
struct IAudioClient {
    vtbl: *const IAudioClientVtbl,
}

#[repr(C)]
struct IAudioClientVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    initialize: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u32,
        i64,
        i64,
        *const WaveFormatEx,
        *const Guid,
    ) -> Hresult,
    get_buffer_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> Hresult,
    get_stream_latency: unsafe extern "system" fn(*mut c_void, *mut i64) -> Hresult,
    get_current_padding: unsafe extern "system" fn(*mut c_void, *mut u32) -> Hresult,
    is_format_supported:
        unsafe extern "system" fn(*mut c_void, u32, *const WaveFormatEx, *mut *mut WaveFormatEx) -> Hresult,
    get_mix_format: unsafe extern "system" fn(*mut c_void, *mut *mut WaveFormatEx) -> Hresult,
    get_device_period: unsafe extern "system" fn(*mut c_void, *mut i64, *mut i64) -> Hresult,
    start: unsafe extern "system" fn(*mut c_void) -> Hresult,
    stop: unsafe extern "system" fn(*mut c_void) -> Hresult,
    reset: unsafe extern "system" fn(*mut c_void) -> Hresult,
    set_event_handle: unsafe extern "system" fn(*mut c_void, isize) -> Hresult,
    get_service: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
}

#[repr(C)]
struct IAudioRenderClient {
    vtbl: *const IAudioRenderClientVtbl,
}

#[repr(C)]
struct IAudioRenderClientVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_buffer: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> Hresult,
    release_buffer: unsafe extern "system" fn(*mut c_void, u32, u32) -> Hresult,
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> Hresult;
    fn CoCreateInstance(
        clsid: *const Guid,
        outer: *mut c_void,
        clsctx: u32,
        iid: *const Guid,
        out: *mut *mut c_void,
    ) -> Hresult;
    fn CoUninitialize();
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attributes: *mut c_void, manual_reset: i32, initial: i32, name: *const u16) -> isize;
    fn SetEvent(event: isize) -> i32;
    fn WaitForSingleObject(event: isize, millis: u32) -> u32;
    fn CloseHandle(handle: isize) -> i32;
}

// MMCSS: tell Windows this thread is an audio render thread, so it gets the
// scheduling and priority the Pro Audio class carries. Without it a busy
// desktop can starve the callback and the output crackles.
#[link(name = "avrt")]
extern "system" {
    fn AvSetMmThreadCharacteristicsW(task: *const u16, index: *mut u32) -> isize;
    fn AvRevertMmThreadCharacteristics(handle: isize) -> i32;
}

fn check(hr: Hresult, what: &str) -> Result<(), String> {
    if hr >= 0 {
        Ok(())
    } else {
        Err(format!("{what} failed: 0x{:08X}", hr as u32))
    }
}

/* --------------------------------------------------------------- the stream */

/// A running output stream. Dropping it stops the thread and joins it.
pub struct Stream {
    stop: Arc<AtomicBool>,
    wake: Arc<AtomicIsize>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Stream {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let event = self.wake.load(Ordering::SeqCst);
        if event != 0 {
            unsafe {
                SetEvent(event);
            }
        }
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
/// alive until `Stream::stop` has joined, which is the only rule the pointer
/// needs.
struct Ctx(*mut c_void);
unsafe impl Send for Ctx {}

/// Open the default output device and start rendering on a thread of its own.
/// The thread does its own COM setup as MTA and is torn down by `stop`, so no
/// interface outlives the thread that owns it.
pub fn start(sample_rate: u32, render: RenderFn, context: *mut c_void) -> Result<Stream, String> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let stop = Arc::new(AtomicBool::new(false));
    let wake = Arc::new(AtomicIsize::new(0));
    let thread = {
        let stop = stop.clone();
        let wake = wake.clone();
        let ctx = Ctx(context);
        std::thread::Builder::new()
            .name("edo-wasapi".into())
            .spawn(move || audio_thread(sample_rate, render, ctx, stop, wake, ready_tx))
            .map_err(|e| format!("wasapi thread: {e}"))?
    };
    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(Stream {
            stop,
            wake,
            thread: Some(thread),
        }),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            // The thread is still setting up. Ask it to stop and wait, or a
            // detached thread would hold the device for the process lifetime.
            stop.store(true, Ordering::SeqCst);
            let event = wake.load(Ordering::SeqCst);
            if event != 0 {
                unsafe {
                    SetEvent(event);
                }
            }
            let _ = thread.join();
            Err("WASAPI did not start in time".into())
        }
    }
}

fn audio_thread(
    sample_rate: u32,
    render: RenderFn,
    ctx: Ctx,
    stop: Arc<AtomicBool>,
    wake: Arc<AtomicIsize>,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) {
    unsafe {
        // MTA: the interface pointers are used on this thread only, and the
        // window thread keeps its own apartment for OLE.
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED);
    }
    // "Pro Audio" is the task name Windows documents for render threads. A
    // failure is not fatal: the thread runs without the boost.
    let task: Vec<u16> = "Pro Audio\0".encode_utf16().collect();
    let mut task_index = 0u32;
    let mmcss = unsafe { AvSetMmThreadCharacteristicsW(task.as_ptr(), &mut task_index) };
    let started = run_stream(sample_rate, render, ctx, &stop, &wake, &ready);
    if mmcss != 0 {
        unsafe { AvRevertMmThreadCharacteristics(mmcss) };
    }
    unsafe { CoUninitialize() };
    if let Err(e) = started {
        let _ = ready.send(Err(e));
    }
}

fn run_stream(
    sample_rate: u32,
    render: RenderFn,
    ctx: Ctx,
    stop: &AtomicBool,
    wake: &AtomicIsize,
    ready: &std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    unsafe {
        let mut enumerator: *mut IMMDeviceEnumerator = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_MMDEVICEENUMERATOR,
            std::ptr::null_mut(),
            CLSCTX_ALL,
            &IID_IMMDEVICEENUMERATOR,
            &mut enumerator as *mut _ as *mut *mut c_void,
        );
        check(hr, "CoCreateInstance(MMDeviceEnumerator)")?;

        let mut device: *mut IMMDevice = std::ptr::null_mut();
        let hr = ((*(*enumerator).vtbl).get_default_audio_endpoint)(
            enumerator as *mut c_void,
            ERENDER,
            ECONSOLE,
            &mut device,
        );
        release(enumerator as *mut c_void);
        check(hr, "GetDefaultAudioEndpoint")?;

        let mut client: *mut IAudioClient = std::ptr::null_mut();
        let hr = ((*(*device).vtbl).activate)(
            device as *mut c_void,
            &IID_IAUDIOCLIENT,
            CLSCTX_ALL,
            std::ptr::null_mut(),
            &mut client as *mut _ as *mut *mut c_void,
        );
        release(device as *mut c_void);
        check(hr, "IMMDevice::Activate(IAudioClient)")?;

        let event = CreateEventW(std::ptr::null_mut(), 0, 0, std::ptr::null());
        if event == 0 {
            // Read the error before releasing anything: a COM call can change
            // the thread's last error.
            let why = daruma_platform::describe_last_error();
            release(client as *mut c_void);
            return Err(format!("CreateEventW failed: {why}"));
        }
        wake.store(event, Ordering::SeqCst);

        let format = WaveFormatExtensible::float_stereo(sample_rate);
        let flags = STREAMFLAGS_EVENTCALLBACK
            | STREAMFLAGS_AUTOCONVERTPCM
            | STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let hr = ((*(*client).vtbl).initialize)(
            client as *mut c_void,
            SHAREMODE_SHARED,
            flags,
            BUFFER_HNS,
            0,
            &format.format as *const WaveFormatEx,
            std::ptr::null(),
        );
        if hr < 0 {
            CloseHandle(event);
            release(client as *mut c_void);
            return Err(format!("IAudioClient::Initialize failed: 0x{:08X}", hr as u32));
        }

        let hr = ((*(*client).vtbl).set_event_handle)(client as *mut c_void, event);
        if hr < 0 {
            CloseHandle(event);
            release(client as *mut c_void);
            return Err(format!("IAudioClient::SetEventHandle failed: 0x{:08X}", hr as u32));
        }

        let mut buffer_frames = 0u32;
        let hr = ((*(*client).vtbl).get_buffer_size)(client as *mut c_void, &mut buffer_frames);
        if hr < 0 || buffer_frames == 0 {
            CloseHandle(event);
            release(client as *mut c_void);
            return Err(format!(
                "IAudioClient::GetBufferSize failed: 0x{:08X}",
                hr as u32
            ));
        }

        let mut render_client: *mut IAudioRenderClient = std::ptr::null_mut();
        let hr = ((*(*client).vtbl).get_service)(
            client as *mut c_void,
            &IID_IAUDIORENDERCLIENT,
            &mut render_client as *mut _ as *mut *mut c_void,
        );
        if hr < 0 || render_client.is_null() {
            CloseHandle(event);
            release(client as *mut c_void);
            return Err(format!("IAudioClient::GetService failed: 0x{:08X}", hr as u32));
        }

        // One silent buffer before Start: Windows starts the clock on the first
        // release, and an empty buffer avoids a click from uninitialised memory.
        let _ = fill(render_client, buffer_frames);

        let hr = ((*(*client).vtbl).start)(client as *mut c_void);
        if hr < 0 {
            release(render_client as *mut c_void);
            CloseHandle(event);
            release(client as *mut c_void);
            return Err(format!("IAudioClient::Start failed: 0x{:08X}", hr as u32));
        }
        let _ = ready.send(Ok(()));

        let mut left = vec![0.0f32; buffer_frames as usize];
        let mut right = vec![0.0f32; buffer_frames as usize];
        let mut underruns: u64 = 0;
        while !stop.load(Ordering::SeqCst) {
            let waited = WaitForSingleObject(event, 200);
            if waited != WAIT_OBJECT_0 {
                if waited == 0xFFFF_FFFF {
                    break;
                }
                underruns += 1;
                continue;
            }
            let mut padding = 0u32;
            let hr = ((*(*client).vtbl).get_current_padding)(client as *mut c_void, &mut padding);
            if hr < 0 {
                break;
            }
            let available = buffer_frames.saturating_sub(padding);
            if available == 0 {
                continue;
            }
            let frames = available as usize;
            left.resize(frames, 0.0);
            right.resize(frames, 0.0);
            left.fill(0.0);
            right.fill(0.0);
            render(ctx.0, &mut left, &mut right);
            let mut data: *mut u8 = std::ptr::null_mut();
            let hr = ((*(*render_client).vtbl).get_buffer)(
                render_client as *mut c_void,
                available,
                &mut data,
            );
            if hr < 0 || data.is_null() {
                break;
            }
            let out = std::slice::from_raw_parts_mut(data as *mut f32, frames * 2);
            for i in 0..frames {
                out[2 * i] = left[i];
                out[2 * i + 1] = right[i];
            }
            let hr = ((*(*render_client).vtbl).release_buffer)(
                render_client as *mut c_void,
                available,
                0,
            );
            if hr < 0 {
                break;
            }
        }

        let _ = ((*(*client).vtbl).stop)(client as *mut c_void);
        release(render_client as *mut c_void);
        // Clear the shared handle before closing it, so a late `stop` cannot
        // signal a value Windows has already handed to something else.
        wake.store(0, Ordering::SeqCst);
        CloseHandle(event);
        release(client as *mut c_void);
        if underruns > 0 {
            eprintln!("[edo-host] wasapi: {underruns} waits without an event");
        }
        Ok(())
    }
}

/// Fill one block with silence and hand it to the device.
unsafe fn fill(render_client: *mut IAudioRenderClient, frames: u32) -> Result<(), String> {
    let mut data: *mut u8 = std::ptr::null_mut();
    let hr = ((*(*render_client).vtbl).get_buffer)(
        render_client as *mut c_void,
        frames,
        &mut data,
    );
    check(hr, "IAudioRenderClient::GetBuffer")?;
    if data.is_null() {
        return Err("IAudioRenderClient::GetBuffer returned null".into());
    }
    std::slice::from_raw_parts_mut(data as *mut f32, frames as usize * 2).fill(0.0);
    let hr = ((*(*render_client).vtbl).release_buffer)(
        render_client as *mut c_void,
        frames,
        0,
    );
    check(hr, "IAudioRenderClient::ReleaseBuffer")
}
