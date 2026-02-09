use crate::features::recording::{RecordingService, RecordingState};

#[tauri::command]
pub fn recording_get_state(service: tauri::State<'_, RecordingService>) -> RecordingState {
    service.state()
}
