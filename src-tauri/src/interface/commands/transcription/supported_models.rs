use serde::Serialize;

use crate::features::transcription::domain::{
    is_supported_whisper_model, supported_whisper_models,
};

#[derive(Debug, Clone, Serialize)]
pub struct SupportedTranscriptionModel {
    pub id: &'static str,
    pub label: &'static str,
    pub sublabel: &'static str,
    pub model_repo_id: &'static str,
    pub model_revision: Option<&'static str>,
}

pub fn list_supported_transcription_models() -> Vec<SupportedTranscriptionModel> {
    supported_whisper_models()
        .iter()
        .map(|model| SupportedTranscriptionModel {
            id: model.id,
            label: model.label,
            sublabel: model.sublabel,
            model_repo_id: model.repo_id,
            model_revision: model.revision,
        })
        .collect()
}

pub fn is_supported_transcription_model(repo_id: &str, revision: Option<&str>) -> bool {
    is_supported_whisper_model(repo_id, revision)
}
