use serde::{Deserialize, Serialize};

use crate::features::transcription::domain::{ParakeetEncoderBackend, ParakeetPrecisionOverride};
use crate::infrastructure::system::hardware_detect::{detect, HardwareCapabilities};
use crate::infrastructure::transcription::parakeet_tdt::{
    resolve_parakeet_choice, ParakeetChoiceReason,
};

#[derive(Debug, Clone, Deserialize)]
pub struct ParakeetResolutionArgs {
    pub encoder_backend: ParakeetEncoderBackend,
    pub precision_override: ParakeetPrecisionOverride,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParakeetResolutionResponse {
    pub precision: ResolvedPrecisionDto,
    pub reason: ParakeetChoiceReason,
    pub capabilities: HardwareCapabilities,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolvedPrecisionDto {
    Quality,
    Balanced,
}

#[tauri::command]
pub fn transcription_resolve_parakeet_choice(
    args: ParakeetResolutionArgs,
) -> std::result::Result<ParakeetResolutionResponse, String> {
    let caps = detect();
    let choice = resolve_parakeet_choice(args.encoder_backend, args.precision_override, &caps);
    let precision = match choice.precision {
        crate::features::transcription::domain::ParakeetResolvedPrecision::Quality => {
            ResolvedPrecisionDto::Quality
        }
        crate::features::transcription::domain::ParakeetResolvedPrecision::Balanced => {
            ResolvedPrecisionDto::Balanced
        }
    };
    Ok(ParakeetResolutionResponse {
        precision,
        reason: choice.reason,
        capabilities: caps,
    })
}
