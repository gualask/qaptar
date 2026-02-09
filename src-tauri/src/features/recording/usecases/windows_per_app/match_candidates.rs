use crate::domain::AppSelection;
use crate::features::recording::dto::ProcessInfo;

pub(super) struct SelectionMatcher<'a> {
    exe_path: Option<&'a str>,
    name: Option<&'a str>,
}

impl<'a> SelectionMatcher<'a> {
    pub(super) fn from_selection(selection: &'a AppSelection) -> Self {
        Self {
            exe_path: selection.exe_path.as_deref(),
            name: selection.name.as_deref(),
        }
    }

    pub(super) fn collect_candidate_pids(&self, processes: &[ProcessInfo]) -> Vec<u32> {
        let mut candidates: Vec<u32> = processes
            .iter()
            .filter(|p| {
                if let Some(exe_path) = self.exe_path {
                    return p
                        .exe_path
                        .as_deref()
                        .map(|x| x.eq_ignore_ascii_case(exe_path))
                        .unwrap_or(false);
                }
                if let Some(name) = self.name {
                    return p.name.eq_ignore_ascii_case(name);
                }
                false
            })
            .map(|p| p.pid)
            .collect();

        candidates.sort_unstable();
        candidates.dedup();
        candidates
    }
}
