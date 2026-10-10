use serde::{Deserialize, Serialize};

use crate::domain::HardwareCapabilities;
use crate::features::transcription::domain::{
    resolve_parakeet_choice, ParakeetChoiceReason, ParakeetEncoderBackend,
    ParakeetPrecisionOverride, ParakeetResolvedPrecision,
};
use crate::features::transcription::TranscriptionService;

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
    service: tauri::State<'_, TranscriptionService>,
    args: ParakeetResolutionArgs,
) -> std::result::Result<ParakeetResolutionResponse, String> {
    let caps = service.ports().hardware.capabilities();
    let choice = resolve_parakeet_choice(args.encoder_backend, args.precision_override, &caps);
    let precision = match choice.precision {
        ParakeetResolvedPrecision::Quality => ResolvedPrecisionDto::Quality,
        ParakeetResolvedPrecision::Balanced => ResolvedPrecisionDto::Balanced,
    };
    Ok(ParakeetResolutionResponse {
        precision,
        reason: choice.reason,
        capabilities: caps,
    })
}
