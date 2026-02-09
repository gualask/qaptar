use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AppSelector {
    ByExePath { exe_path: String },
    ByName { name: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CaptureMode {
    #[default]
    SystemMix,
    App {
        #[serde(default)]
        selected_app: Option<AppSelector>,
    },
}
