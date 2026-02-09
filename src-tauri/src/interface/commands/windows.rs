use crate::features::recording::dto::{ProcessInfo, RenderDeviceInfo};
use crate::features::recording::SystemQueryService;

#[tauri::command]
pub fn windows_list_processes(
    system: tauri::State<'_, SystemQueryService>,
) -> std::result::Result<Vec<ProcessInfo>, String> {
    system.list_processes().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn windows_list_active_audio_session_pids(
    system: tauri::State<'_, SystemQueryService>,
) -> std::result::Result<Vec<u32>, String> {
    system
        .list_active_audio_session_pids()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn windows_list_render_devices(
    system: tauri::State<'_, SystemQueryService>,
) -> std::result::Result<Vec<RenderDeviceInfo>, String> {
    system.list_render_devices().map_err(|e| e.to_string())
}
