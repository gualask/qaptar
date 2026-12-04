use super::match_candidates::selector_key;
use super::{AppSelector, ProcessInfo};

/// An app the user can record: the running processes one selector matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub selector: AppSelector,
    pub display: String,
    pub pids: Vec<u32>,
}

/// The apps among `processes`, grouped as a selector matches them and sorted
/// by name.
pub fn app_entries(processes: &[ProcessInfo]) -> Vec<AppEntry> {
    let mut entries: Vec<(String, AppEntry)> = Vec::new();
    for process in processes {
        let selector = AppSelector::from_process(process);
        let key = selector_key(&selector);
        match entries.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, entry)) => entry.pids.push(process.pid),
            None => entries.push((
                key,
                AppEntry {
                    display: selector.display(),
                    selector,
                    pids: vec![process.pid],
                },
            )),
        }
    }
    let mut entries: Vec<AppEntry> = entries.into_iter().map(|(_, entry)| entry).collect();
    for entry in &mut entries {
        entry.pids.sort_unstable();
    }
    entries.sort_by_key(|entry| entry.display.to_lowercase());
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, name: &str, exe_path: Option<&str>) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid: 0,
            name: name.into(),
            exe_path: exe_path.map(Into::into),
        }
    }

    #[test]
    fn processes_of_one_executable_make_one_app_named_by_its_file() {
        let entries = app_entries(&[
            process(30, "zoom.exe", Some(r"C:\Zoom\Zoom.exe")),
            process(12, "Teams.exe", Some(r"C:\Teams\Teams.exe")),
            process(7, "zoom.exe", Some(r"c:/zoom/zoom.exe")),
            process(4, "System", None),
        ]);

        let names: Vec<_> = entries.iter().map(|entry| entry.display.as_str()).collect();
        assert_eq!(names, ["System", "Teams.exe", "Zoom.exe"]);
        assert_eq!(entries[2].pids, [7, 30]);
        assert_eq!(
            entries[0].selector,
            AppSelector::ByName {
                name: "System".into()
            }
        );
    }
}
