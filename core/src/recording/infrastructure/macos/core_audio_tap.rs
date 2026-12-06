use std::ffi::{CStr, c_void};
use std::mem::{self, MaybeUninit};
use std::ptr::{self, NonNull};
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use coreaudio::audio_unit::audio_format::LinearPcmFlags;
use coreaudio::audio_unit::macos_helpers::{
    find_matching_physical_format, get_default_device_id, set_device_physical_stream_format,
    set_device_sample_rate,
};
use coreaudio::audio_unit::{SampleFormat, StreamFormat};
use objc2::{AnyThread, rc::Retained};
use objc2_core_audio::{
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart,
    AudioDeviceStop, AudioHardwareCreateAggregateDevice, AudioHardwareCreateProcessTap,
    AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap,
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, CATapDescription,
    CATapMuteBehavior, kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceTapAutoStartKey, kAudioAggregateDeviceTapListKey,
    kAudioAggregateDeviceUIDKey, kAudioDevicePropertyDeviceUID, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey,
    kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp,
};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFMutableDictionary, CFRetained, CFString, kCFAllocatorDefault,
    kCFTypeArrayCallBacks, kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks,
};
use objc2_foundation::{NSArray, NSNumber, NSString};

use super::capture_ring::{CaptureReader, CaptureWriter, capture_ring};

/// How much system audio the ring holds while the recording thread catches up.
const RING_SECONDS: usize = 2;

static AGGREGATE_INSTANCE_COUNTER: AtomicU32 = AtomicU32::new(0);

type CFStringRef = *mut c_void;

pub struct CoreAudioLoopbackStream {
    aggregate: Option<CoreAudioTapAggregate>,
    io_proc_id: AudioDeviceIOProcID,
    io_proc_context: Option<Box<IoProcContext>>,
    callback_count: Arc<AtomicUsize>,
    callback_sample_count: Arc<AtomicUsize>,
    stream_config: cpal::StreamConfig,
    started: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CoreAudioLoopbackStats {
    pub callbacks: usize,
    pub callback_samples: usize,
}

impl CoreAudioLoopbackStream {
    /// The stream and the end of the ring its samples arrive at.
    pub fn new() -> Result<(Self, CaptureReader), String> {
        let aggregate = CoreAudioTapAggregate::from_default_output()?;
        let stream_config = aggregate.stream_config()?;
        configure_device_format(aggregate.aggregate_device_id, &stream_config)?;
        let (writer, reader) = capture_ring(
            usize::from(stream_config.channels),
            RING_SECONDS.saturating_mul(stream_config.sample_rate as usize),
        );

        let callback_count = Arc::new(AtomicUsize::new(0));
        let callback_sample_count = Arc::new(AtomicUsize::new(0));
        let mut io_proc_context = Box::new(IoProcContext {
            writer,
            callback_count: Arc::clone(&callback_count),
            callback_sample_count: Arc::clone(&callback_sample_count),
        });
        let mut io_proc_id: AudioDeviceIOProcID = None;
        let status = unsafe {
            AudioDeviceCreateIOProcID(
                aggregate.aggregate_device_id,
                Some(audio_device_io_proc),
                io_proc_context.as_mut() as *mut IoProcContext as *mut c_void,
                NonNull::from(&mut io_proc_id),
            )
        };
        check_os_status(status, "AudioDeviceCreateIOProcID")?;
        let Some(io_proc_id) = io_proc_id else {
            return Err("AudioDeviceCreateIOProcID returned a null IOProcID".to_string());
        };

        let stream = Self {
            aggregate: Some(aggregate),
            io_proc_id: Some(io_proc_id),
            io_proc_context: Some(io_proc_context),
            callback_count,
            callback_sample_count,
            stream_config,
            started: false,
        };
        Ok((stream, reader))
    }

    pub fn play(&mut self) -> Result<(), String> {
        if self.started {
            return Ok(());
        }

        let aggregate = self
            .aggregate
            .as_ref()
            .ok_or_else(|| "CoreAudio loopback aggregate is already closed".to_string())?;
        let status = unsafe { AudioDeviceStart(aggregate.aggregate_device_id, self.io_proc_id) };
        check_os_status(status, "AudioDeviceStart")?;
        self.started = true;
        Ok(())
    }

    pub fn stats(&self) -> CoreAudioLoopbackStats {
        CoreAudioLoopbackStats {
            callbacks: self.callback_count.load(Ordering::Relaxed),
            callback_samples: self.callback_sample_count.load(Ordering::Relaxed),
        }
    }

    pub fn stream_config(&self) -> cpal::StreamConfig {
        self.stream_config
    }
}

impl Drop for CoreAudioLoopbackStream {
    fn drop(&mut self) {
        if let Some(aggregate) = self.aggregate.take() {
            spawn_core_audio_cleanup(
                aggregate,
                self.io_proc_id,
                self.io_proc_context.take(),
                self.started,
            );
        }
    }
}

fn spawn_core_audio_cleanup(
    aggregate: CoreAudioTapAggregate,
    io_proc_id: AudioDeviceIOProcID,
    io_proc_context: Option<Box<IoProcContext>>,
    started: bool,
) {
    std::thread::spawn(move || {
        unsafe {
            if started {
                let _ = AudioDeviceStop(aggregate.aggregate_device_id, io_proc_id);
            }
            let _ = AudioDeviceDestroyIOProcID(aggregate.aggregate_device_id, io_proc_id);
        }
        drop(io_proc_context);
        drop(aggregate);
    });
}

/// Only the IOProc touches it while the stream runs.
struct IoProcContext {
    writer: CaptureWriter,
    callback_count: Arc<AtomicUsize>,
    callback_sample_count: Arc<AtomicUsize>,
}

unsafe extern "C-unwind" fn audio_device_io_proc(
    _device_id: AudioObjectID,
    _now: NonNull<AudioTimeStamp>,
    input_data: NonNull<AudioBufferList>,
    _input_time: NonNull<AudioTimeStamp>,
    _output_data: NonNull<AudioBufferList>,
    _output_time: NonNull<AudioTimeStamp>,
    client_data: *mut c_void,
) -> i32 {
    if client_data.is_null() {
        return 0;
    }

    let context = unsafe { &mut *(client_data as *mut IoProcContext) };
    context.callback_count.fetch_add(1, Ordering::Relaxed);
    let samples = push_audio_buffer_list(unsafe { input_data.as_ref() }, &mut context.writer);
    context
        .callback_sample_count
        .fetch_add(samples, Ordering::Relaxed);
    0
}

/// Writes the callback's samples to the ring, interleaving them when CoreAudio
/// delivers one buffer per channel, without allocating.
fn push_audio_buffer_list(buffer_list: &AudioBufferList, writer: &mut CaptureWriter) -> usize {
    let buffer_count = buffer_list.mNumberBuffers as usize;
    if buffer_count == 0 {
        return 0;
    }
    let buffers = unsafe { slice::from_raw_parts(buffer_list.mBuffers.as_ptr(), buffer_count) };
    let samples_of = |buffer: &AudioBuffer| -> &[f32] {
        if buffer.mData.is_null() {
            return &[];
        }
        let len = buffer.mDataByteSize as usize / mem::size_of::<f32>();
        unsafe { slice::from_raw_parts(buffer.mData as *const f32, len) }
    };

    if let [buffer] = buffers {
        let samples = samples_of(buffer);
        writer.push(samples.len(), samples.iter().copied());
        return samples.len();
    }

    let frames = buffers
        .iter()
        .map(|buffer| samples_of(buffer).len())
        .min()
        .unwrap_or(0);
    let len = frames * buffer_count;
    if buffers.iter().any(|buffer| samples_of(buffer).is_empty()) {
        // A channel without data: the frames cannot be put together.
        let delivered = buffers.iter().map(|buffer| samples_of(buffer).len()).sum();
        writer.drop_samples(delivered);
        return 0;
    }
    writer.push(
        len,
        (0..frames).flat_map(|frame| buffers.iter().map(move |buffer| samples_of(buffer)[frame])),
    );
    len
}

fn configure_device_format(
    aggregate_device_id: AudioObjectID,
    config: &cpal::StreamConfig,
) -> Result<(), String> {
    let stream_format = StreamFormat {
        sample_rate: config.sample_rate as f64,
        sample_format: SampleFormat::F32,
        flags: LinearPcmFlags::empty(),
        channels: u32::from(config.channels),
    };

    if let Some(asbd) = find_matching_physical_format(aggregate_device_id, stream_format) {
        set_device_physical_stream_format(aggregate_device_id, asbd)
            .map_err(|e| format!("set CoreAudio loopback physical stream format failed: {e}"))?;
        return Ok(());
    }

    set_device_sample_rate(aggregate_device_id, config.sample_rate as f64)
        .map_err(|e| format!("set CoreAudio loopback sample rate failed: {e}"))
}

struct CoreAudioTapAggregate {
    tap_id: AudioObjectID,
    aggregate_device_id: AudioObjectID,
}

impl CoreAudioTapAggregate {
    fn from_default_output() -> Result<Self, String> {
        let output_device_id = get_default_device_id(false)
            .ok_or_else(|| "no default macOS output device available".to_string())?;

        let pid = std::process::id();
        let instance = AGGREGATE_INSTANCE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let processes = NSArray::new();
        let device_uid = device_uid(output_device_id)?;
        let tap_desc = unsafe {
            CATapDescription::initWithProcesses_andDeviceUID_withStream(
                CATapDescription::alloc(),
                &processes,
                device_uid.as_ref(),
                0,
            )
        };
        unsafe {
            tap_desc.setMuteBehavior(CATapMuteBehavior::Unmuted);
            tap_desc.setName(&NSString::from_str(&format!(
                "qaptar output recorder {pid}.{instance}"
            )));
            tap_desc.setMixdown(true);
            tap_desc.setPrivate(true);
            tap_desc.setExclusive(true);
        };

        let mut tap_obj_id: MaybeUninit<AudioObjectID> = MaybeUninit::uninit();
        let tap_id = unsafe {
            let status =
                AudioHardwareCreateProcessTap(Some(tap_desc.as_ref()), tap_obj_id.as_mut_ptr());
            check_os_status(status, "AudioHardwareCreateProcessTap")?;
            tap_obj_id.assume_init()
        };
        let tap_uid = unsafe { tap_desc.UUID().UUIDString() };

        let aggregate_props = create_audio_aggregate_device_properties(
            tap_uid,
            &format!("com.andrea.qaptar.LoopbackAggregate.{pid}.{instance}"),
            &format!("qaptar loopback aggregate {pid}.{instance}"),
        );
        let mut aggregate_device_id: AudioObjectID = 0;
        let status = unsafe {
            AudioHardwareCreateAggregateDevice(
                aggregate_props.as_ref(),
                NonNull::from(&mut aggregate_device_id),
            )
        };
        if let Err(e) = check_os_status(status, "AudioHardwareCreateAggregateDevice") {
            unsafe {
                let _ = AudioHardwareDestroyProcessTap(tap_id);
            }
            return Err(e);
        }

        Ok(Self {
            tap_id,
            aggregate_device_id,
        })
    }

    fn stream_config(&self) -> Result<cpal::StreamConfig, String> {
        let stream_format = self.tap_stream_format()?;
        if stream_format.sample_format != SampleFormat::F32 {
            return Err(format!(
                "macOS loopback tap format is not Float32 ({:?})",
                stream_format.sample_format
            ));
        }

        let sample_rate = stream_format.sample_rate.round();
        if !(1.0..=384_000.0).contains(&sample_rate) {
            return Err(format!(
                "macOS loopback tap sample rate is out of range ({})",
                stream_format.sample_rate
            ));
        }

        let channels = u16::try_from(stream_format.channels).map_err(|_| {
            format!(
                "macOS loopback tap channel count is out of range ({})",
                stream_format.channels
            )
        })?;
        if channels == 0 {
            return Err("macOS loopback tap reported zero channels".to_string());
        }

        Ok(cpal::StreamConfig {
            channels,
            sample_rate: sample_rate as u32,
            buffer_size: cpal::BufferSize::Default,
        })
    }

    fn tap_stream_format(&self) -> Result<StreamFormat, String> {
        let mut asbd = MaybeUninit::<AudioStreamBasicDescription>::zeroed();
        let mut size = mem::size_of::<AudioStreamBasicDescription>() as u32;
        let property = AudioObjectPropertyAddress {
            mSelector: kAudioTapPropertyFormat,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };

        let status = unsafe {
            AudioObjectGetPropertyData(
                self.tap_id,
                NonNull::from(&property),
                0,
                ptr::null(),
                NonNull::from(&mut size),
                NonNull::new(asbd.as_mut_ptr())
                    .ok_or_else(|| "allocate macOS loopback tap format failed".to_string())?
                    .cast(),
            )
        };
        check_os_status(
            status,
            "AudioObjectGetPropertyData(kAudioTapPropertyFormat)",
        )?;

        StreamFormat::from_asbd(unsafe { asbd.assume_init() })
            .map_err(|e| format!("read macOS loopback tap stream format failed: {e}"))
    }
}

impl Drop for CoreAudioTapAggregate {
    fn drop(&mut self) {
        unsafe {
            let _ = AudioHardwareDestroyAggregateDevice(self.aggregate_device_id);
            let _ = AudioHardwareDestroyProcessTap(self.tap_id);
        }
    }
}

fn device_uid(device_id: AudioObjectID) -> Result<Retained<NSString>, String> {
    let mut cfstring: CFStringRef = std::ptr::null_mut();
    let mut size = std::mem::size_of::<CFStringRef>() as u32;
    let property = AudioObjectPropertyAddress {
        mSelector: kAudioDevicePropertyDeviceUID,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };

    let status = unsafe {
        AudioObjectGetPropertyData(
            device_id,
            NonNull::from(&property),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut cfstring).cast(),
        )
    };
    check_os_status(
        status,
        "AudioObjectGetPropertyData(kAudioDevicePropertyDeviceUID)",
    )?;

    if cfstring.is_null() {
        return Err("default macOS output device has no CoreAudio UID".to_string());
    }

    unsafe {
        Retained::retain(cfstring as *mut NSString)
            .ok_or_else(|| "retain default macOS output device UID failed".to_string())
    }
}

fn check_os_status(status: i32, operation: &str) -> Result<(), String> {
    if status == 0 {
        return Ok(());
    }
    Err(format!(
        "{operation} failed with CoreAudio OSStatus {status}"
    ))
}

fn to_cfstring(cstr: &'static CStr) -> CFRetained<CFString> {
    unsafe { CFString::with_c_string(kCFAllocatorDefault, cstr.as_ptr(), 0x08000100) }.unwrap()
}

fn create_audio_aggregate_device_properties(
    tap_uid: Retained<NSString>,
    aggregate_uid: &str,
    aggregate_name: &str,
) -> CFRetained<CFDictionary> {
    let tap_inner = unsafe {
        let dict = CFMutableDictionary::new(
            kCFAllocatorDefault,
            2,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        )
        .unwrap();

        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioSubTapUIDKey) as *const _ as *const c_void,
            &*tap_uid as *const _ as *const c_void,
        );
        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioSubTapDriftCompensationKey) as *const _ as *const c_void,
            &*NSNumber::initWithBool(NSNumber::alloc(), true) as *const _ as *const c_void,
        );

        dict
    };
    let tap_entries = [tap_inner];
    let taps = unsafe {
        CFArray::new(
            kCFAllocatorDefault,
            tap_entries.as_ptr() as *mut *const c_void,
            tap_entries.len() as _,
            &kCFTypeArrayCallBacks,
        )
        .unwrap()
    };

    unsafe {
        let dict = CFMutableDictionary::new(
            kCFAllocatorDefault,
            5,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        )
        .unwrap();

        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioAggregateDeviceNameKey) as *const _ as *const c_void,
            &*CFString::from_str(aggregate_name) as *const _ as *const c_void,
        );
        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioAggregateDeviceUIDKey) as *const _ as *const c_void,
            &*CFString::from_str(aggregate_uid) as *const _ as *const c_void,
        );
        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioAggregateDeviceTapListKey) as *const _ as *const c_void,
            &*taps as *const _ as *const c_void,
        );
        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioAggregateDeviceTapAutoStartKey) as *const _ as *const c_void,
            // Auto start makes the tap wait for an app that writes audio:
            // in silence the IOProc then never runs and the capture fails
            // with no frames. Started with the device, it records silence.
            &*NSNumber::initWithBool(NSNumber::alloc(), false) as *const _ as *const c_void,
        );
        CFMutableDictionary::set_value(
            Some(dict.as_ref()),
            &*to_cfstring(kAudioAggregateDeviceIsPrivateKey) as *const _ as *const c_void,
            &*NSNumber::initWithBool(NSNumber::alloc(), true) as *const _ as *const c_void,
        );

        CFRetained::cast_unchecked::<CFDictionary>(dict)
    }
}
