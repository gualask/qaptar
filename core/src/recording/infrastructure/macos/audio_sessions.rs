//! Process objects are Core Audio identifiers, distinct from OS process IDs.
//! An output stream can be active even while its samples are silent.
use objc2_core_audio::{
    AudioObjectID, AudioObjectPropertySelector, kAudioHardwareBadObjectError,
    kAudioProcessPropertyIsRunningInput, kAudioProcessPropertyIsRunningOutput,
    kAudioProcessPropertyPID,
};

use super::processes::{app_snapshot, audio_lineage, running_apps};
use super::properties;
use crate::recording::application::ports::{ProcessAudioSnapshot, ProcessesPort};
use crate::shared::kernel::error::{AppError, AppResult};

pub(super) struct MacApps;

impl ProcessesPort for MacApps {
    fn audio_snapshot(&self, _: Option<&str>) -> AppResult<ProcessAudioSnapshot> {
        let players = clients(Clients::Playing)
            .map_err(|error| AppError::infrastructure("list audio clients", error))?;
        Ok(app_snapshot(
            running_apps(),
            players.into_iter().map(|(_, family)| family),
        ))
    }
}

enum Clients {
    Playing,
    Connected,
}

/// A client may disappear between listing its object and reading a property.
fn property(object: AudioObjectID, key: AudioObjectPropertySelector) -> Result<u32, String> {
    // All process properties used here are 32-bit PIDs or UInt32 flags.
    match unsafe { properties::read::<u32>(object, key) } {
        Ok(value) => Ok(value),
        Err(status) if status == kAudioHardwareBadObjectError => Ok(0),
        Err(status) => Err(format!(
            "read Core Audio process property {key:#x} failed ({status})"
        )),
    }
}

fn clients(filter: Clients) -> Result<Vec<(AudioObjectID, Vec<u32>)>, String> {
    let mut clients = Vec::new();
    for object in properties::process_objects()? {
        let pid = property(object, kAudioProcessPropertyPID)?;
        if pid <= 1 || pid > i32::MAX as u32 || pid == std::process::id() {
            continue;
        }
        if matches!(filter, Clients::Playing)
            && property(object, kAudioProcessPropertyIsRunningOutput)? == 0
        {
            continue;
        }
        let family = audio_lineage(pid);
        if !family.is_empty() {
            clients.push((object, family));
        }
    }
    Ok(clients)
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct AppAudio {
    pub objects: Vec<AudioObjectID>,
    pub uses_input: bool,
}

impl AppAudio {
    /// Include connected clients even between playback bursts. Only the
    /// picker and the start of a job need to know whether output is active.
    pub(super) fn read(root: u32, monitor_input: bool) -> Result<Self, String> {
        Self::for_tree(root, clients(Clients::Connected)?.into_iter(), |object| {
            Ok(monitor_input && property(object, kAudioProcessPropertyIsRunningInput)? != 0)
        })
    }

    fn for_tree(
        root: u32,
        clients: impl Iterator<Item = (AudioObjectID, Vec<u32>)>,
        uses_input: impl Fn(AudioObjectID) -> Result<bool, String>,
    ) -> Result<Self, String> {
        let mut audio = Self::default();
        for (object, family) in clients {
            if family.contains(&root) {
                audio.objects.push(object);
                audio.uses_input = audio.uses_input || uses_input(object)?;
            }
        }
        audio.objects.sort_unstable();
        Ok(audio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_the_render_tap_and_auto_mic_follow_only_the_selected_tree() {
        // Core Audio objects here deliberately differ from the OS PIDs.
        let clients = || [(29, vec![7]), (3, vec![8, 7]), (12, vec![9, 20])].into_iter();
        let audio = AppAudio::for_tree(7, clients(), |object| Ok(object == 12)).unwrap();
        assert_eq!(audio.objects, [3, 29]);
        assert!(!audio.uses_input, "a different app is using the mic");
        let audio = AppAudio::for_tree(7, clients(), |object| Ok(object == 3)).unwrap();
        assert!(audio.uses_input, "the helper is using the mic");
        let empty = AppAudio::for_tree(77, clients(), |_| unreachable!()).unwrap();
        assert_eq!(empty, AppAudio::default());
    }
}
