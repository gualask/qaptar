use serde::{Deserialize, Serialize};

use crate::shared::kernel::error::{AppError, AppResult};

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

pub fn validate_app_selector_for_capture(selection: &AppSelector) -> AppResult<()> {
    match selection {
        AppSelector::ByExePath { exe_path } if !exe_path.trim().is_empty() => Ok(()),
        AppSelector::ByName { name } if !name.trim().is_empty() => Ok(()),
        _ => Err(AppError::invalid_input(
            "select an app (app capture) or switch to system-mix",
        )),
    }
}
