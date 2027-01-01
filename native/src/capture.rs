//! Microphone capture for audio lane takes.
//!
//! On macOS `--capture` opens the default input device through an Audio Unit
//! HAL output unit in input-only mode, stores mono float frames, and writes a
//! 16-bit mono WAV when the stop file appears or the time limit is reached.
//! Other platforms report a clear error instead of pretending to record.

use std::path::Path;

pub fn run(out: &Path, stop_file: Option<&Path>, max_seconds: f64) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        run_macos(out, stop_file, max_seconds)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (out, stop_file, max_seconds);
        Err("audio capture is available on macOS only".into())
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use crate::ffi::*;
    use crate::wav;
    use std::ffi::c_void;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const SAMPLE_RATE: f64 = 48_000.0;
    /// Ten minutes of mono float audio: the UI's capture limit.
    const MAX_FRAMES: usize = 60 * 10 * 48_000;
    const SLICE_FRAMES: usize = 4096;
    const K_AUDIO_OUTPUT_UNIT_PROPERTY_CURRENT_DEVICE: u32 = 2000;
    const K_AUDIO_OUTPUT_UNIT_PROPERTY_ENABLE_IO: u32 = 2003;
    const K_AUDIO_OUTPUT_UNIT_PROPERTY_SET_INPUT_CALLBACK: u32 = 2005;
    const K_AUDIO_UNIT_SUBTYPE_HAL_OUTPUT: u32 = u32::from_be_bytes(*b"ahal");
    const K_AUDIO_OBJECT_SYSTEM: u32 = 1;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct AudioObjectPropertyAddress {
        mSelector: u32,
        mScope: u32,
        mElement: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyData(
            inObjectID: u32,
            inAddress: *const AudioObjectPropertyAddress,
            inQualifierDataSize: u32,
            inQualifierData: *const c_void,
            ioDataSize: *mut u32,
            outData: *mut c_void,
        ) -> OSStatus;
    }

    struct CaptureState {
        pcm: Mutex<Vec<f32>>,
        failed: AtomicBool,
    }

    struct InputRef {
        unit: AudioUnit,
        state: Arc<CaptureState>,
        scratch: Vec<f32>,
        abl: AudioBufferList2,
    }

    extern "C" fn input_cb(
        in_ref: *mut c_void,
        io_action_flags: *mut u32,
        in_time_stamp: *const AudioTimeStamp,
        _in_bus: u32,
        in_number_frames: u32,
        _io_data: *mut AudioBufferList2,
    ) -> OSStatus {
        if in_ref.is_null() {
            return 0;
        }
        let rf = unsafe { &mut *(in_ref as *mut InputRef) };
        let n = (in_number_frames as usize).min(rf.scratch.len());
        if n == 0 {
            return 0;
        }
        let buf_ptr = rf.scratch.as_mut_ptr();
        rf.abl.mNumberBuffers = 1;
        rf.abl.mBuffers[0].mNumberChannels = 1;
        rf.abl.mBuffers[0].mDataByteSize = (rf.scratch.len() * 4) as u32;
        rf.abl.mBuffers[0].mData = buf_ptr as *mut c_void;
        rf.abl.mBuffers[1].mNumberChannels = 0;
        rf.abl.mBuffers[1].mDataByteSize = 0;
        rf.abl.mBuffers[1].mData = std::ptr::null_mut();
        let unit = rf.unit;
        let st = unsafe {
            AudioUnitRender(
                unit,
                io_action_flags,
                in_time_stamp,
                1,
                n as u32,
                &mut rf.abl as *mut AudioBufferList2 as *mut AudioBufferList,
            )
        };
        if st != 0 {
            rf.state.failed.store(true, Ordering::Relaxed);
            return st;
        }
        let bytes = (rf.abl.mBuffers[0].mDataByteSize as usize).min(n * 4);
        let got = bytes / 4;
        if got == 0 {
            return 0;
        }
        if let Ok(mut dst) = rf.state.pcm.try_lock() {
            let room = MAX_FRAMES.saturating_sub(dst.len());
            let keep = got.min(room);
            if keep > 0 {
                dst.extend_from_slice(&rf.scratch[..keep]);
            }
        }
        0
    }

    unsafe fn set_prop(
        unit: AudioUnit,
        id: u32,
        scope: u32,
        element: u32,
        data: *const c_void,
        size: u32,
        what: &str,
    ) -> Result<(), String> {
        let st = unsafe { AudioUnitSetProperty(unit, id, scope, element, data, size) };
        if st != 0 {
            Err(format!("{what} rejected ({st})"))
        } else {
            Ok(())
        }
    }

    fn default_input_device() -> Result<u32, String> {
        let addr = AudioObjectPropertyAddress {
            mSelector: u32::from_be_bytes(*b"dIn "),
            mScope: u32::from_be_bytes(*b"glob"),
            mElement: 0,
        };
        let mut dev: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let st = unsafe {
            AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM,
                &addr,
                0,
                std::ptr::null(),
                &mut size,
                &mut dev as *mut u32 as *mut c_void,
            )
        };
        if st != 0 || dev == 0 {
            return Err(format!("no default audio input device (status {st})"));
        }
        Ok(dev)
    }

    fn capture_frames(
        unit: AudioUnit,
        stop_file: Option<&Path>,
        max_seconds: f64,
    ) -> Result<Vec<f32>, String> {
        let device = default_input_device()?;
        let enable: u32 = 1;
        let disable: u32 = 0;
        let asbd = AudioStreamBasicDescription {
            mSampleRate: SAMPLE_RATE,
            mFormatID: K_AUDIO_FORMAT_LINEAR_PCM,
            mFormatFlags: K_AUDIO_FORMAT_FLAG_IS_FLOAT | K_AUDIO_FORMAT_FLAG_IS_PACKED,
            mBytesPerPacket: 4,
            mFramesPerPacket: 1,
            mBytesPerFrame: 4,
            mChannelsPerFrame: 1,
            mBitsPerChannel: 32,
            mReserved: 0,
        };
        let state = Arc::new(CaptureState {
            pcm: Mutex::new(Vec::new()),
            failed: AtomicBool::new(false),
        });
        let zero = AudioBuffer {
            mNumberChannels: 0,
            mDataByteSize: 0,
            mData: std::ptr::null_mut(),
        };
        let mut rf = Box::new(InputRef {
            unit,
            state: state.clone(),
            scratch: vec![0.0f32; SLICE_FRAMES],
            abl: AudioBufferList2 {
                mNumberBuffers: 1,
                mBuffers: [
                    AudioBuffer {
                        mNumberChannels: 1,
                        mDataByteSize: (SLICE_FRAMES * 4) as u32,
                        mData: std::ptr::null_mut(),
                    },
                    zero,
                ],
            },
        });
        let rf_ptr = &mut *rf as *mut InputRef as *mut c_void;
        let cb = AURenderCallbackStruct {
            inputProc: Some(input_cb),
            inputProcRefCon: rf_ptr,
        };
        unsafe {
            set_prop(
                unit,
                K_AUDIO_OUTPUT_UNIT_PROPERTY_ENABLE_IO,
                K_AUDIO_UNIT_SCOPE_INPUT,
                1,
                &enable as *const u32 as *const c_void,
                4,
                "input bus enable",
            )?;
            set_prop(
                unit,
                K_AUDIO_OUTPUT_UNIT_PROPERTY_ENABLE_IO,
                K_AUDIO_UNIT_SCOPE_OUTPUT,
                0,
                &disable as *const u32 as *const c_void,
                4,
                "output bus disable",
            )?;
            set_prop(
                unit,
                K_AUDIO_OUTPUT_UNIT_PROPERTY_CURRENT_DEVICE,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &device as *const u32 as *const c_void,
                4,
                "input device selection",
            )?;
            set_prop(
                unit,
                K_AUDIO_UNIT_PROPERTY_STREAM_FORMAT,
                K_AUDIO_UNIT_SCOPE_INPUT,
                1,
                &asbd as *const AudioStreamBasicDescription as *const c_void,
                std::mem::size_of::<AudioStreamBasicDescription>() as u32,
                "mono input format",
            )?;
            set_prop(
                unit,
                K_AUDIO_OUTPUT_UNIT_PROPERTY_SET_INPUT_CALLBACK,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &cb as *const AURenderCallbackStruct as *const c_void,
                std::mem::size_of::<AURenderCallbackStruct>() as u32,
                "input callback",
            )?;
            let max_frames: u32 = SLICE_FRAMES as u32;
            set_prop(
                unit,
                K_AUDIO_UNIT_PROPERTY_MAXIMUM_FRAMES_PER_SLICE,
                K_AUDIO_UNIT_SCOPE_GLOBAL,
                0,
                &max_frames as *const u32 as *const c_void,
                4,
                "maximum slice",
            )?;
        }
        let st = unsafe { AudioUnitInitialize(unit) };
        if st != 0 {
            return Err(format!("AudioUnitInitialize failed ({st})"));
        }
        let st = unsafe { AudioOutputUnitStart(unit) };
        if st != 0 {
            unsafe { AudioUnitUninitialize(unit) };
            return Err(format!("AudioOutputUnitStart failed ({st})"));
        }
        let limit = if max_seconds.is_finite() {
            max_seconds.clamp(0.05, 600.0)
        } else {
            600.0
        };
        let started = Instant::now();
        while started.elapsed().as_secs_f64() < limit {
            if stop_file.map(|p| p.exists()).unwrap_or(false) {
                break;
            }
            if state.failed.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        unsafe {
            AudioOutputUnitStop(unit);
            AudioUnitUninitialize(unit);
        }
        let failed = state.failed.load(Ordering::Relaxed);
        let frames = {
            match state.pcm.lock() {
                Ok(mut guard) => std::mem::take(&mut *guard),
                Err(_) => Vec::new(),
            }
        };
        drop(rf);
        if failed {
            return Err("audio input stopped with a render error".into());
        }
        Ok(frames)
    }

    pub fn run(out: &Path, stop_file: Option<&Path>, max_seconds: f64) -> Result<(), String> {
        let desc = AudioComponentDescription {
            componentType: K_AUDIO_UNIT_TYPE_OUTPUT,
            componentSubType: K_AUDIO_UNIT_SUBTYPE_HAL_OUTPUT,
            componentManufacturer: K_AUDIO_UNIT_MANUFACTURER_APPLE,
            componentFlags: 0,
            componentFlagsMask: 0,
        };
        let comp = unsafe { AudioComponentFindNext(std::ptr::null_mut(), &desc) };
        if comp.is_null() {
            return Err("HAL output AudioUnit not found".into());
        }
        let mut unit: AudioUnit = std::ptr::null_mut();
        let st = unsafe { AudioComponentInstanceNew(comp, &mut unit) };
        if st != 0 || unit.is_null() {
            return Err(format!("AudioComponentInstanceNew failed ({st})"));
        }
        let captured = capture_frames(unit, stop_file, max_seconds);
        unsafe { AudioComponentInstanceDispose(unit) };
        let frames = captured?;
        if frames.is_empty() {
            return Err("no audio frames captured (check microphone permission and input device)".into());
        }
        let part = out.with_extension("wav.part");
        let write = wav::write_mono_16(&part, SAMPLE_RATE as u32, &frames)
            .and_then(|_| std::fs::rename(&part, out));
        if let Err(e) = write {
            let _ = std::fs::remove_file(&part);
            return Err(format!("write {}: {e}", out.display()));
        }
        println!(
            "[capture] wrote {}: {} frames at {} Hz mono",
            out.display(),
            frames.len(),
            SAMPLE_RATE as u32
        );
        Ok(())
    }
}

#[cfg(target_os = "macos")]
use mac::run as run_macos;
