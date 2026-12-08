//! Minimal hand-written bindings for the parts of AudioToolbox / CoreFoundation
//! we need to host Audio Unit instruments. Declared by hand (rather than via
//! bindgen) so the build has no libclang or SDK-header dependency.
#![allow(
    non_snake_case,
    non_camel_case_types,
    dead_code,
    clippy::upper_case_acronyms
)]

use std::ffi::{c_char, c_void};

pub type OSStatus = i32;
pub type AudioUnit = *mut c_void;
pub type AudioComponent = *mut c_void;
pub type CFStringRef = *const c_void;
pub type CFTypeRef = *const c_void;
pub type CFDataRef = *const c_void;
pub type CFAllocatorRef = *const c_void;
pub type CFURLRef = *const c_void;
pub type CFBundleRef = *const c_void;

/// kCFPropertyListXMLFormat_v1_0 — AU class info round-trips as an XML plist.
pub const K_CF_PROPERTY_LIST_XML_FORMAT: isize = 100;
pub type CFIndex = isize;
pub type Boolean = u8;

pub const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

/// kAudioTimeStampSampleTimeValid — plugins use this to advance their timebase.
pub const K_AUDIO_TIME_STAMP_SAMPLE_TIME_VALID: u32 = 1 << 0;

pub const K_AUDIO_UNIT_TYPE_MUSIC_DEVICE: u32 = u32::from_be_bytes(*b"aumu");
/// Effect units: what an insert in the chain can host.
pub const K_AUDIO_UNIT_TYPE_EFFECT: u32 = u32::from_be_bytes(*b"aufx");
pub const K_AUDIO_UNIT_TYPE_MUSIC_EFFECT: u32 = u32::from_be_bytes(*b"aumf");
pub const K_AUDIO_UNIT_TYPE_OUTPUT: u32 = u32::from_be_bytes(*b"auou");
pub const K_AUDIO_UNIT_SUBTYPE_DEFAULT_OUTPUT: u32 = u32::from_be_bytes(*b"def ");
pub const K_AUDIO_UNIT_MANUFACTURER_APPLE: u32 = u32::from_be_bytes(*b"appl");

pub const K_AUDIO_UNIT_SCOPE_GLOBAL: u32 = 0;
pub const K_AUDIO_UNIT_SCOPE_INPUT: u32 = 1;
pub const K_AUDIO_UNIT_SCOPE_OUTPUT: u32 = 2;

pub const K_AUDIO_UNIT_PROPERTY_CLASS_INFO: u32 = 0;
pub const K_AUDIO_UNIT_PROPERTY_STREAM_FORMAT: u32 = 8;
/// kAudioUnitProperty_ElementCount: how many buses a scope has. Ask it with
/// element 0 before assuming an instrument has no audio inputs.
pub const K_AUDIO_UNIT_PROPERTY_ELEMENT_COUNT: u32 = 11;
pub const K_AUDIO_UNIT_PROPERTY_MAXIMUM_FRAMES_PER_SLICE: u32 = 14;
pub const K_AUDIO_UNIT_PROPERTY_SET_RENDER_CALLBACK: u32 = 23;

pub const K_AUDIO_UNIT_PROPERTY_LATENCY: u32 = 12;
/// kAudioUnitProperty_CocoaUI: hands back an `AudioUnitCocoaViewInfo` naming
/// the bundle and class that draw the plugin's editor.
pub const K_AUDIO_UNIT_PROPERTY_COCOA_UI: u32 = 31;
/// The parameter ids an Audio Unit has, and what each one is: its name, its
/// range and whether it can be written.
pub const K_AUDIO_UNIT_PROPERTY_PARAMETER_LIST: u32 = 3;
pub const K_AUDIO_UNIT_PROPERTY_PARAMETER_INFO: u32 = 4;
/// `kAudioUnitParameterFlag_IsWritable`: a parameter with this set can be set.
pub const K_AUDIO_UNIT_PARAMETER_FLAG_WRITABLE: u32 = 1;
/// `kAudioUnitParameterFlag_IsReadable`: the unit publishes an access level.
pub const K_AUDIO_UNIT_PARAMETER_FLAG_READABLE: u32 = 1 << 1;
/// Set when the CFString a parameter hands back is the host's to release; when
/// it is clear the string belongs to the unit and must be left alone.
pub const K_AUDIO_UNIT_PARAMETER_FLAG_CF_NAME_RELEASE: u32 = 1 << 4;

/// kCFURLPOSIXPathStyle, for turning the editor bundle's URL into a log path.
pub const K_CF_URL_POSIX_PATH_STYLE: isize = 0;

pub const K_AUDIO_FORMAT_LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
pub const K_AUDIO_FORMAT_FLAG_IS_FLOAT: u32 = 1 << 0;
pub const K_AUDIO_FORMAT_FLAG_IS_PACKED: u32 = 1 << 3;
pub const K_AUDIO_FORMAT_FLAG_IS_NON_INTERLEAVED: u32 = 1 << 5;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AudioComponentDescription {
    pub componentType: u32,
    pub componentSubType: u32,
    pub componentManufacturer: u32,
    pub componentFlags: u32,
    pub componentFlagsMask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AudioStreamBasicDescription {
    pub mSampleRate: f64,
    pub mFormatID: u32,
    pub mFormatFlags: u32,
    pub mBytesPerPacket: u32,
    pub mFramesPerPacket: u32,
    pub mBytesPerFrame: u32,
    pub mChannelsPerFrame: u32,
    pub mBitsPerChannel: u32,
    pub mReserved: u32,
}

impl AudioStreamBasicDescription {
    pub fn float_stereo(sr: f64) -> Self {
        Self {
            mSampleRate: sr,
            mFormatID: K_AUDIO_FORMAT_LINEAR_PCM,
            mFormatFlags: K_AUDIO_FORMAT_FLAG_IS_FLOAT
                | K_AUDIO_FORMAT_FLAG_IS_PACKED
                | K_AUDIO_FORMAT_FLAG_IS_NON_INTERLEAVED,
            mBytesPerPacket: 4,
            mFramesPerPacket: 1,
            mBytesPerFrame: 4,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 32,
            mReserved: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AudioBuffer {
    pub mNumberChannels: u32,
    pub mDataByteSize: u32,
    pub mData: *mut c_void,
}

#[repr(C)]
pub struct AudioBufferList {
    pub mNumberBuffers: u32,
    pub mBuffers: [AudioBuffer; 1],
}

/// Same layout as AudioBufferList for the two-channel case we always use.
#[repr(C)]
pub struct AudioBufferList2 {
    pub mNumberBuffers: u32,
    pub mBuffers: [AudioBuffer; 2],
}

/// kAudioUnitProperty_CocoaUI's value. `mCocoaAUViewClass` is a NULL-terminated
/// array in the header (a flexible array member); hosting only ever needs the
/// first class name, which is why one slot is declared here.
#[repr(C)]
pub struct AudioUnitCocoaViewInfo {
    pub mCocoaAUViewBundleLocation: CFURLRef,
    pub mCocoaAUViewClass: [CFStringRef; 1],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SMPTETime {
    pub mSubframes: i16,
    pub mSubframeDivisor: i16,
    pub mCounter: u32,
    pub mType: u32,
    pub mFlags: u32,
    pub mHours: i16,
    pub mMinutes: i16,
    pub mSeconds: i16,
    pub mFrames: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AudioTimeStamp {
    pub mSampleTime: f64,
    pub mHostTime: u64,
    pub mRateScalar: f64,
    pub mWordClockTime: u64,
    pub mSMPTETime: SMPTETime,
    pub mFlags: u32,
    pub mReserved: u32,
}

pub type AURenderCallback = extern "C" fn(
    in_ref_con: *mut c_void,
    io_action_flags: *mut u32,
    in_time_stamp: *const AudioTimeStamp,
    in_bus_number: u32,
    in_number_frames: u32,
    io_data: *mut AudioBufferList2,
) -> OSStatus;

#[repr(C)]
pub struct AURenderCallbackStruct {
    pub inputProc: Option<AURenderCallback>,
    pub inputProcRefCon: *mut c_void,
}

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    pub fn AudioComponentFindNext(
        inComponent: AudioComponent,
        inDesc: *const AudioComponentDescription,
    ) -> AudioComponent;
    pub fn AudioComponentCopyName(
        inComponent: AudioComponent,
        outName: *mut CFStringRef,
    ) -> OSStatus;
    pub fn AudioComponentGetDescription(
        inComponent: AudioComponent,
        outDesc: *mut AudioComponentDescription,
    ) -> OSStatus;
    pub fn AudioComponentInstanceNew(
        inComponent: AudioComponent,
        outInstance: *mut AudioUnit,
    ) -> OSStatus;
    pub fn AudioComponentInstanceDispose(inInstance: AudioUnit) -> OSStatus;

    pub fn AudioUnitInitialize(ci: AudioUnit) -> OSStatus;
    pub fn AudioUnitUninitialize(ci: AudioUnit) -> OSStatus;
    pub fn AudioUnitSetProperty(
        ci: AudioUnit,
        inID: u32,
        inScope: u32,
        inElement: u32,
        inData: *const c_void,
        inDataSize: u32,
    ) -> OSStatus;
    pub fn AudioUnitGetProperty(
        ci: AudioUnit,
        inID: u32,
        inScope: u32,
        inElement: u32,
        outData: *mut c_void,
        ioDataSize: *mut u32,
    ) -> OSStatus;
    pub fn AudioUnitGetParameter(
        ci: AudioUnit,
        inID: u32,
        inScope: u32,
        inElement: u32,
        outValue: *mut f32,
    ) -> OSStatus;
    pub fn AudioUnitSetParameter(
        ci: AudioUnit,
        inID: u32,
        inScope: u32,
        inElement: u32,
        inValue: f32,
        inBufferOffsetInFrames: u32,
    ) -> OSStatus;
    pub fn AudioUnitRender(
        ci: AudioUnit,
        ioActionFlags: *mut u32,
        inTimeStamp: *const AudioTimeStamp,
        inOutputBusNumber: u32,
        inNumberFrames: u32,
        ioData: *mut AudioBufferList,
    ) -> OSStatus;
    pub fn AudioUnitReset(ci: AudioUnit, inScope: u32, inElement: u32) -> OSStatus;
    pub fn AudioOutputUnitStart(ci: AudioUnit) -> OSStatus;
    pub fn AudioOutputUnitStop(ci: AudioUnit) -> OSStatus;

    pub fn MusicDeviceMIDIEvent(
        inUnit: AudioUnit,
        inStatus: u32,
        inData1: u32,
        inData2: u32,
        inOffsetSampleFrame: u32,
    ) -> OSStatus;
    pub fn MusicDeviceSysEx(inUnit: AudioUnit, inData: *const u8, inLength: u32) -> OSStatus;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub fn CFStringGetCString(
        theString: CFStringRef,
        buffer: *mut c_char,
        bufferSize: CFIndex,
        encoding: u32,
    ) -> Boolean;
    pub fn CFStringGetLength(theString: CFStringRef) -> CFIndex;
    pub fn CFRelease(cf: CFTypeRef);

    pub fn CFDataCreate(allocator: CFAllocatorRef, bytes: *const u8, length: CFIndex) -> CFDataRef;
    pub fn CFDataGetBytePtr(theData: CFDataRef) -> *const u8;
    pub fn CFDataGetLength(theData: CFDataRef) -> CFIndex;
    pub fn CFPropertyListCreateData(
        allocator: CFAllocatorRef,
        propertyList: CFTypeRef,
        format: isize,
        options: usize,
        error: *mut CFTypeRef,
    ) -> CFDataRef;
    pub fn CFBundleCreate(allocator: CFAllocatorRef, bundleURL: CFURLRef) -> CFBundleRef;
    pub fn CFBundleLoadExecutable(bundle: CFBundleRef) -> Boolean;
    pub fn CFURLCopyFileSystemPath(anURL: CFURLRef, pathStyle: isize) -> CFStringRef;
    pub fn CFPropertyListCreateWithData(
        allocator: CFAllocatorRef,
        dataRef: CFDataRef,
        options: usize,
        format: *mut isize,
        error: *mut CFTypeRef,
    ) -> CFTypeRef;
}

pub fn fourcc(code: u32) -> String {
    let bytes = code.to_be_bytes();
    bytes
        .iter()
        .map(|b| {
            if b.is_ascii_graphic() || *b == b' ' {
                *b as char
            } else {
                '?'
            }
        })
        .collect()
}
