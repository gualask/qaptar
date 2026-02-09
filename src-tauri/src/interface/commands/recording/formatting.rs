pub(super) fn format_mode(mode: &crate::domain::CaptureMode) -> String {
    match mode {
        crate::domain::CaptureMode::SystemMix => "system-mix".to_string(),
        crate::domain::CaptureMode::App { selected_app } => {
            let Some(selection) = selected_app else {
                return "app: <none>".to_string();
            };
            match selection {
                crate::domain::AppSelector::ByExePath { exe_path } => {
                    format!("app: {}", exe_path.trim())
                }
                crate::domain::AppSelector::ByName { name } => format!("app: {}", name.trim()),
            }
        }
    }
}

pub(super) fn format_mic_mode(m: crate::domain::MicMode) -> &'static str {
    match m {
        crate::domain::MicMode::Off => "off",
        crate::domain::MicMode::On => "on",
        crate::domain::MicMode::Auto => "auto",
    }
}
