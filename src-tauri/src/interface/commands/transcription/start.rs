use serde::Deserialize;

use crate::features::transcription::domain::{ModelRef, ParakeetTdtTuning, TranscriptionOptions};
use crate::features::transcription::{StartTranscriptionRequest, TranscriptionService};
use crate::interface::ui::events::emit_transcription_state;
use crate::shared::logging::LogLevel;

use super::super::ui_log::append_and_emit_log;
use super::callbacks::make_transcription_command_callbacks;
use super::run_state_path;
use super::supported_models::is_supported_transcription_model;

#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptionStartArgs {
    pub wav_path: String,
    pub model_repo_id: String,
    pub model_revision: Option<String>,
    pub language: Option<String>,
    pub return_timestamps: bool,
    #[serde(default)]
    pub cpu_threads: u16,
    #[serde(default = "default_chunk_len_s")]
    pub chunk_len_s: f32,
    #[serde(default = "default_overlap_s")]
    pub overlap_s: f32,
    #[serde(default)]
    pub parakeet_tdt: Option<ParakeetTdtTuning>,
}

fn default_chunk_len_s() -> f32 {
    30.0
}

fn default_overlap_s() -> f32 {
    3.0
}

#[tauri::command]
pub fn transcription_start(
    app: tauri::AppHandle,
    service: tauri::State<'_, TranscriptionService>,
    args: TranscriptionStartArgs,
) -> std::result::Result<String, String> {
    let wav_path = std::path::PathBuf::from(args.wav_path);
    if !is_supported_transcription_model(&args.model_repo_id, args.model_revision.as_deref()) {
        return Err(format!(
            "unsupported transcription model: {}{}",
            args.model_repo_id,
            args.model_revision
                .as_deref()
                .map(|r| format!("@{r}"))
                .unwrap_or_default()
        ));
    }
    let options = TranscriptionOptions {
        model: ModelRef {
            repo_id: args.model_repo_id,
            revision: args.model_revision,
        },
        language: args.language,
        return_timestamps: args.return_timestamps,
        max_new_tokens: 256,
        cpu_threads: args.cpu_threads,
        parakeet_tdt: args.parakeet_tdt.unwrap_or_default(),
    };

    let run_state_path = run_state_path::compute_run_state_path(&app, &wav_path)?;

    service.clear_logs();
    append_and_emit_log(
        &app,
        &*service,
        crate::interface::ui::events::emit_transcription_log_entry,
        "transcription",
        LogLevel::Info,
        "Start requested",
        Some(wav_path.display().to_string()),
    );

    let callbacks = make_transcription_command_callbacks(app.clone());

    service
        .start(StartTranscriptionRequest {
            wav_path,
            run_state_path: run_state_path.clone(),
            options,
            chunk_len_s: args.chunk_len_s,
            overlap_s: args.overlap_s,
            on_started: Some(callbacks.on_started),
            on_progress: Some(callbacks.on_progress),
            on_model_download: Some(callbacks.on_model_download),
            on_log: Some(callbacks.on_log),
            on_chunk: Some(callbacks.on_chunk),
            on_finished: Some(callbacks.on_finished),
        })
        .map_err(|e| e.to_string())?;

    emit_transcription_state(&app, service.state());
    Ok(run_state_path.display().to_string())
}
