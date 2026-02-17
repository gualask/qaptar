use serde::Serialize;

use crate::features::transcription::domain::{
    is_supported_transcription_model as domain_is_supported_transcription_model,
    supported_transcription_models, TranscriptionModelKind,
};

#[derive(Debug, Clone, Serialize)]
pub struct SupportedTranscriptionModel {
    pub id: &'static str,
    pub label: &'static str,
    pub sublabel: &'static str,
    pub model_kind: &'static str,
    pub model_repo_id: &'static str,
    pub model_revision: Option<&'static str>,
}

pub fn list_supported_transcription_models() -> Vec<SupportedTranscriptionModel> {
    supported_transcription_models()
        .iter()
        .map(|model| SupportedTranscriptionModel {
            id: model.id,
            label: model.label,
            sublabel: model.sublabel,
            model_kind: model_kind_label(model.kind),
            model_repo_id: model.repo_id,
            model_revision: model.revision,
        })
        .collect()
}

pub fn is_supported_transcription_model(repo_id: &str, revision: Option<&str>) -> bool {
    domain_is_supported_transcription_model(repo_id, revision)
}

fn model_kind_label(kind: TranscriptionModelKind) -> &'static str {
    match kind {
        TranscriptionModelKind::Whisper => "whisper",
        TranscriptionModelKind::ParakeetTdt => "parakeet_tdt",
    }
}
