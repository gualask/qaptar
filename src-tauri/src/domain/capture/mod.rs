use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppSelection {
    pub pid: Option<u32>,
    pub name: Option<String>,
    pub exe_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CaptureMode {
    #[default]
    SystemMix,
    App {
        #[serde(default)]
        selected_app: Option<AppSelection>,
    },
}
