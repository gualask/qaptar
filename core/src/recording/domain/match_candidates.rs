use crate::recording::domain::AppSelector;
use crate::recording::domain::ProcessInfo;

pub(crate) struct SelectionMatcher<'a> {
    selection: &'a AppSelector,
}

impl<'a> SelectionMatcher<'a> {
    pub(crate) fn from_selection(selection: &'a AppSelector) -> Self {
        Self { selection }
    }

    pub(crate) fn collect_candidate_pids(&self, processes: &[ProcessInfo]) -> Vec<u32> {
        let mut candidates: Vec<u32> = processes
            .iter()
            .filter(|p| match self.selection {
                AppSelector::ByExePath { exe_path } => {
                    let Some(want) = normalize_exe_path(exe_path) else {
                        return false;
                    };
                    p.exe_path
                        .as_deref()
                        .and_then(normalize_exe_path)
                        .map(|path| path.eq_ignore_ascii_case(want.as_str()))
                        .unwrap_or(false)
                }
                AppSelector::ByName { name } => {
                    let want = name.trim();
                    !want.is_empty() && p.name.eq_ignore_ascii_case(want)
                }
            })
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
        AppSelector::ByExePath { exe_path } => format!(
            "exe:{}",
            normalize_exe_path(exe_path)
                .unwrap_or_default()
                .to_ascii_lowercase()
        ),
        AppSelector::ByName { name } => format!("name:{}", name.trim().to_ascii_lowercase()),
    }
}

fn normalize_exe_path(value: &str) -> Option<String> {
    let mut path = value.trim().replace('/', "\\");
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        path = format!(r"\\{rest}");
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        path = rest.to_string();
    }
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}
