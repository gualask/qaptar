use serde::{Deserialize, Serialize};

use super::{CaptureError, ProcessInfo};
use crate::shared::kernel::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

impl AppSelector {
    /// The selector that picks `process`: its executable, or its name.
    pub fn from_process(process: &ProcessInfo) -> Self {
        match &process.exe_path {
            Some(exe_path) => Self::ByExePath {
                exe_path: exe_path.clone(),
            },
            None => Self::ByName {
                name: process.name.clone(),
            },
        }
    }

    /// The executable's file name, or the process name.
    pub fn display(&self) -> String {
        match self {
            Self::ByExePath { exe_path } => exe_path
                .rsplit(['/', '\\'])
                .find(|part| !part.is_empty())
                .unwrap_or(exe_path)
                .to_string(),
            Self::ByName { name } => name.clone(),
        }
    }
}

pub fn validate_app_selector_for_capture(selection: &AppSelector) -> AppResult<()> {
    match selection {
        AppSelector::ByExePath { exe_path } if !exe_path.trim().is_empty() => Ok(()),
        AppSelector::ByName { name } if !name.trim().is_empty() => Ok(()),
        _ => Err(AppError::from_rule(CaptureError::NoAppSelected)),
    }
}
