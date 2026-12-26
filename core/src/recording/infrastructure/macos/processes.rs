//! Expose applications to the picker. Core Audio usually sees a browser's
//! audio helper, while the user selects its parent application.
use std::mem::{MaybeUninit, size_of};
use std::path::Path;

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};

use crate::recording::application::ports::ProcessAudioSnapshot;
use crate::recording::domain::match_candidates::SelectionMatcher;
use crate::recording::domain::{AppSelector, ProcessInfo, ProcessTree};

/// A child with an active output belongs under its app in the picker. Add
/// standalone players that have no entry in NSWorkspace as separate apps.
pub(super) fn app_snapshot(
    mut processes: Vec<ProcessInfo>,
    players: impl Iterator<Item = Vec<u32>>,
) -> ProcessAudioSnapshot {
    let mut playing = Vec::new();
    for family in players {
        playing.extend_from_slice(&family);
        if processes.iter().any(|app| family.contains(&app.pid)) {
            continue;
        }
        if let Some(player) = family.first().and_then(|&pid| process(pid)) {
            processes.push(player);
        }
    }
    playing.sort_unstable();
    playing.dedup();
    ProcessAudioSnapshot { processes, playing }
}

pub(super) fn running_apps() -> Vec<ProcessInfo> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .filter_map(|app| u32::try_from(app.processIdentifier()).ok())
            .filter(|pid| *pid != std::process::id())
            .filter_map(process)
            .collect()
    })
}

fn executable(pid: u32) -> Option<String> {
    let mut buffer = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let length = unsafe {
        libc::proc_pidpath(
            pid.try_into().ok()?,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
        )
    };
    let path = std::str::from_utf8(buffer.get(..usize::try_from(length).ok()?)?).ok()?;
    (!path.is_empty()).then(|| path.to_owned())
}

fn process(pid: u32) -> Option<ProcessInfo> {
    let path = executable(pid)?;
    let name = Path::new(&path).file_name()?.to_str()?;
    Some(ProcessInfo {
        pid,
        parent_pid: 0,
        name: name.into(),
        exe_path: Some(path),
    })
}

fn info(pid: u32) -> Option<libc::proc_bsdinfo> {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    let read = unsafe {
        libc::proc_pidinfo(
            pid.try_into().ok()?,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    // proc_pidinfo returns the full structure size on success.
    (read == size).then(|| unsafe { info.assume_init() })
}

/// A WebKit GPU service is launched by launchd on behalf of a particular
/// app. Different apps use the same service executable, so its path or
/// bundle ID alone must never identify the recording target.
pub(super) fn audio_lineage(pid: u32) -> Vec<u32> {
    let family = ProcessTree::lineage_from(pid, |pid| {
        let parent = info(pid)?.pbi_ppid;
        (parent > 1).then_some(parent)
    });
    if family.len() > 1 {
        return family;
    }
    let Some(path) = executable(pid) else {
        return Vec::new();
    };
    if !path.contains(".xpc/Contents/MacOS/") {
        return family;
    }
    let Some(service) = Instance::current(pid) else {
        return Vec::new();
    };
    service.xpc_lineage(responsible_pid(pid).and_then(Instance::current))
}

/// Resolve the optional libSystem symbol only for XPC services, on the
/// discovery thread. A failed lookup applies only to this client.
fn responsible_pid(pid: u32) -> Option<u32> {
    type Lookup = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
    let symbol = unsafe {
        libc::dlsym(
            libc::RTLD_DEFAULT,
            c"responsibility_get_pid_responsible_for_pid".as_ptr(),
        )
    };
    if symbol.is_null() {
        return None;
    }
    // SAFETY: libSystem stays loaded. The C function takes one pid_t and
    // returns the responsible process's pid_t. No public SDK header declares it.
    let lookup = unsafe { std::mem::transmute::<*mut libc::c_void, Lookup>(symbol) };
    u32::try_from(unsafe { lookup(pid.try_into().ok()?) }).ok()
}

/// Pin the instance as well as the PID. A relaunch or PID reuse ends
/// this recording, even when the new executable has the same path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Instance {
    pid: u32,
    started: (u64, u64),
}

impl Instance {
    pub(super) fn selected(pid: u32, selection: &AppSelector) -> Option<Self> {
        let instance = Self::current(pid)?;
        let process = process(pid)?;
        SelectionMatcher::from_selection(selection)
            .matches(&process)
            .then_some(instance)
    }

    fn current(pid: u32) -> Option<Self> {
        let info = info(pid)?;
        Some(Self {
            pid,
            started: (info.pbi_start_tvsec, info.pbi_start_tvusec),
        })
    }

    fn xpc_lineage(self, owner: Option<Self>) -> Vec<u32> {
        let Some(owner) = owner else {
            return Vec::new();
        };
        if owner.pid <= 1
            || owner.pid == self.pid
            || owner.pid == std::process::id()
            || owner.started > self.started
        {
            return Vec::new();
        }
        vec![owner.pid]
    }

    pub(super) fn alive(self) -> bool {
        Self::current(self.pid) == Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xpc_services_belong_to_their_own_apps_even_with_a_shared_executable() {
        let app = |pid| ProcessInfo {
            pid,
            parent_pid: 0,
            name: format!("App{pid}"),
            exe_path: None,
        };
        let first = std::process::id() + 100;
        let second = first + 1;
        let instance = |pid, started| Instance {
            pid,
            started: (started, 0),
        };
        let webkit = instance(10, 20).xpc_lineage(Some(instance(first, 1)));
        let other = instance(11, 20).xpc_lineage(Some(instance(second, 2)));
        let snapshot = app_snapshot(
            vec![app(first), app(second)],
            [webkit, other, vec![12, first]].into_iter(),
        );
        assert_eq!(snapshot.processes.len(), 2);
        assert_eq!(snapshot.playing, [12, first, second]);
    }

    #[test]
    fn unrelated_or_reused_pids_cannot_claim_an_xpc_service() {
        let service = Instance {
            pid: 70,
            started: (20, 0),
        };
        let owner = Instance {
            pid: 71,
            started: (19, 0),
        };
        for invalid in [
            None,
            Some(service),
            Some(Instance { pid: 1, ..owner }),
            Some(Instance {
                pid: std::process::id(),
                ..owner
            }),
            Some(Instance {
                started: (20, 1),
                ..owner
            }),
        ] {
            assert!(service.xpc_lineage(invalid).is_empty());
        }
    }

    #[test]
    fn a_reused_pid_does_not_keep_the_capture_alive() {
        let pid = std::process::id();
        let selection = AppSelector::from_process(&process(pid).unwrap());
        let mut instance = Instance::selected(pid, &selection).unwrap();
        assert!(instance.alive());
        instance.started.0 += 1;
        assert!(!instance.alive());
        let other = AppSelector::ByName {
            name: "unrelated".to_owned(),
        };
        assert!(Instance::selected(pid, &other).is_none());
    }
}
