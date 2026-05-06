use crate::infrastructure::system::hardware_detect::{detect, HardwareCapabilities};

#[tauri::command]
pub fn system_get_hardware_capabilities() -> HardwareCapabilities {
    detect()
}
