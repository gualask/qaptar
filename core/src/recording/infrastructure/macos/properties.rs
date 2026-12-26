//! Core Audio properties in the global scope of a HAL object.
use std::mem::{MaybeUninit, size_of};
use std::ptr::{self, NonNull};

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertySelector, kAudioHardwareBadPropertySizeError,
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
};

pub(super) fn check_os_status(status: i32, operation: &str) -> Result<(), String> {
    if status == 0 {
        return Ok(());
    }
    Err(format!(
        "{operation} failed with CoreAudio OSStatus {status}"
    ))
}

pub(super) fn address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// # Safety
/// `T` must be the exact type returned by the property, including any ownership
/// convention for an object pointer. HAL writes one such value on success.
pub(super) unsafe fn read<T>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Result<T, i32> {
    let mut value = MaybeUninit::<T>::uninit();
    let mut size = size_of::<T>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address(selector)),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    if status != 0 {
        return Err(status);
    }
    if size as usize != size_of::<T>() {
        return Err(kAudioHardwareBadPropertySizeError);
    }
    Ok(unsafe { value.assume_init() })
}

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;

fn process_list_bytes(property: &AudioObjectPropertyAddress) -> Result<u32, String> {
    let mut size = 0;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            SYSTEM,
            NonNull::from(property),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    };
    check_os_status(status, "read Core Audio process list size")?;
    Ok(size)
}

fn read_process_list(
    property: &AudioObjectPropertyAddress,
    mut size: u32,
) -> Result<Vec<AudioObjectID>, i32> {
    let stride = size_of::<AudioObjectID>();
    let mut objects = vec![0; (size as usize).div_ceil(stride)];
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM,
            NonNull::from(property),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(objects.as_mut_slice()).cast(),
        )
    };
    if status != 0 {
        return Err(status);
    }
    objects.truncate(size as usize / stride);
    Ok(objects)
}

/// A process may connect or disconnect between the size query and the read.
/// Retry a growing list, truncate a shrinking one to the bytes actually read.
pub(super) fn process_objects() -> Result<Vec<AudioObjectID>, String> {
    let property = address(kAudioHardwarePropertyProcessObjectList);
    for _ in 0..3 {
        let size = process_list_bytes(&property)?;
        if size == 0 {
            return Ok(Vec::new());
        }
        match read_process_list(&property, size) {
            Err(status) if status == kAudioHardwareBadPropertySizeError => continue,
            Err(status) => check_os_status(status, "read Core Audio process list")?,
            Ok(objects) => return Ok(objects),
        }
    }
    Err("Core Audio process list changed during every read".into())
}
