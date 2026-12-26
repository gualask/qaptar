use crate::recording::domain::{AppSelector, ProcessInfo};

pub(crate) struct SelectionMatcher<'a> {
    selection: &'a AppSelector,
}

impl<'a> SelectionMatcher<'a> {
    pub(crate) fn from_selection(selection: &'a AppSelector) -> Self {
        Self { selection }
    }

    pub(crate) fn matches(&self, process: &ProcessInfo) -> bool {
        match self.selection {
            AppSelector::ByExePath { exe_path } => {
                let Some(path) = &process.exe_path else {
                    return false;
                };
                !exe_path.trim().is_empty()
                    && normalize_exe_path(exe_path) == normalize_exe_path(path)
            }
            AppSelector::ByName { name } => {
                let want = name.trim();
                !want.is_empty() && process.name.eq_ignore_ascii_case(want)
            }
        }
    }

    pub(crate) fn collect_candidate_pids(&self, processes: &[ProcessInfo]) -> Vec<u32> {
        let mut candidates: Vec<u32> = processes
            .iter()
            .filter(|process| self.matches(process))
            .map(|p| p.pid)
            .collect();

        candidates.sort_unstable();
        candidates.dedup();
        candidates
    }
}

/// What two selectors share when they match the same processes.
pub(crate) fn selector_key(selection: &AppSelector) -> String {
    match selection {
        AppSelector::ByExePath { exe_path } => format!("exe:{}", normalize_exe_path(exe_path)),
        AppSelector::ByName { name } => format!("name:{}", name.trim().to_ascii_lowercase()),
    }
}

fn normalize_exe_path(value: &str) -> String {
    // Absolute POSIX paths may differ by case, trailing spaces or literal
    // backslashes. Keep them distinct on case-sensitive volumes.
    if value.starts_with('/') && !value.starts_with("//") {
        return value.to_owned();
    }
    let mut path = value.trim().replace('/', "\\");
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        path = format!(r"\\{rest}");
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        path = rest.to_string();
    }
    path.make_ascii_lowercase();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dos_paths_fold_case_and_separators() {
        assert_eq!(
            normalize_exe_path(r"\\?\C:\Apps\Player.exe"),
            normalize_exe_path("c:/apps/player.exe")
        );
        assert_ne!(
            normalize_exe_path("/Apps/Player"),
            normalize_exe_path("/apps/Player")
        );
        assert_ne!(
            normalize_exe_path(r"/Apps/A\B"),
            normalize_exe_path("/Apps/A/B")
        );
    }
}
