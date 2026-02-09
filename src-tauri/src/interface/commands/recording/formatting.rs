pub(super) fn format_mode(mode: &crate::domain::CaptureMode) -> String {
    match mode {
        crate::domain::CaptureMode::SystemMix => "system-mix".to_string(),
        crate::domain::CaptureMode::App { selected_app } => {
            let Some(selection) = selected_app else {
                return "app: <none>".to_string();
            };
            let pid = selection
                .pid
                .map(|p| p.to_string())
                .unwrap_or_else(|| "?".to_string());
            let name = selection
                .name
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .or(selection.exe_path.as_deref())
                .unwrap_or("unknown");
            format!("app: {name} (pid {pid})")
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
