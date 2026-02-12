use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SupportedTranscriptionModel {
    pub id: &'static str,
    pub label: &'static str,
    pub sublabel: &'static str,
    pub model_repo_id: &'static str,
    pub model_revision: Option<&'static str>,
}

const SUPPORTED_TRANSCRIPTION_MODELS: [SupportedTranscriptionModel; 5] = [
    SupportedTranscriptionModel {
        id: "tiny",
        label: "Tiny",
        sublabel: "Fastest, lowest quality",
        model_repo_id: "onnx-community/whisper-tiny-ONNX",
        model_revision: None,
    },
    SupportedTranscriptionModel {
        id: "base",
        label: "Base",
        sublabel: "Fast, balanced",
        model_repo_id: "onnx-community/whisper-base-ONNX",
        model_revision: None,
    },
    SupportedTranscriptionModel {
        id: "small",
        label: "Small",
        sublabel: "Better quality, slower",
        model_repo_id: "onnx-community/whisper-small-ONNX",
        model_revision: None,
    },
    SupportedTranscriptionModel {
        id: "medium",
        label: "Medium",
        sublabel: "High quality, heavy on CPU",
        model_repo_id: "onnx-community/whisper-medium-ONNX",
        model_revision: None,
    },
    SupportedTranscriptionModel {
        id: "large-v3",
        label: "Large v3",
        sublabel: "Best quality, very heavy",
        model_repo_id: "onnx-community/whisper-large-v3-ONNX",
        model_revision: None,
    },
];

pub fn list_supported_transcription_models() -> Vec<SupportedTranscriptionModel> {
    SUPPORTED_TRANSCRIPTION_MODELS.to_vec()
}

pub fn is_supported_transcription_model(repo_id: &str, revision: Option<&str>) -> bool {
    let normalized_repo_id = repo_id.trim();
    let normalized_revision =
        revision
            .map(str::trim)
            .and_then(|s| if s.is_empty() { None } else { Some(s) });

    SUPPORTED_TRANSCRIPTION_MODELS.iter().any(|model| {
        if model.model_repo_id != normalized_repo_id {
            return false;
        }

        let model_revision =
            model
                .model_revision
                .map(str::trim)
                .and_then(|s| if s.is_empty() { None } else { Some(s) });

        model_revision == normalized_revision
    })
}
