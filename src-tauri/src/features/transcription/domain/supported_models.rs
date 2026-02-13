#[derive(Debug, Clone, Copy)]
pub struct SupportedWhisperModelDef {
    pub id: &'static str,
    pub label: &'static str,
    pub sublabel: &'static str,
    pub repo_id: &'static str,
    pub revision: Option<&'static str>,
}

pub const SUPPORTED_WHISPER_MODELS: [SupportedWhisperModelDef; 6] = [
    SupportedWhisperModelDef {
        id: "tiny",
        label: "Tiny",
        sublabel: "Fastest, lowest quality",
        repo_id: "onnx-community/whisper-tiny-ONNX",
        revision: None,
    },
    SupportedWhisperModelDef {
        id: "base",
        label: "Base",
        sublabel: "Fast, balanced",
        repo_id: "onnx-community/whisper-base-ONNX",
        revision: None,
    },
    SupportedWhisperModelDef {
        id: "small",
        label: "Small",
        sublabel: "Better quality, slower",
        repo_id: "onnx-community/whisper-small-ONNX",
        revision: None,
    },
    SupportedWhisperModelDef {
        id: "small-ita",
        label: "Small ITA",
        sublabel: "Italian-specialized, moderate speed",
        repo_id: "onnx-community/whisper-small-ita-ONNX",
        revision: None,
    },
    SupportedWhisperModelDef {
        id: "medium",
        label: "Medium",
        sublabel: "High quality, heavy on CPU",
        repo_id: "onnx-community/whisper-medium-ONNX",
        revision: None,
    },
    SupportedWhisperModelDef {
        id: "large-v3",
        label: "Large v3",
        sublabel: "Best quality, very heavy",
        repo_id: "onnx-community/whisper-large-v3-ONNX",
        revision: None,
    },
];

pub fn supported_whisper_models() -> &'static [SupportedWhisperModelDef] {
    &SUPPORTED_WHISPER_MODELS
}

pub fn is_supported_whisper_repo_id(repo_id: &str) -> bool {
    let normalized_repo_id = repo_id.trim();
    SUPPORTED_WHISPER_MODELS
        .iter()
        .any(|model| model.repo_id == normalized_repo_id)
}

pub fn is_supported_whisper_model(repo_id: &str, revision: Option<&str>) -> bool {
    let normalized_repo_id = repo_id.trim();
    let normalized_revision =
        revision
            .map(str::trim)
            .and_then(|s| if s.is_empty() { None } else { Some(s) });

    SUPPORTED_WHISPER_MODELS.iter().any(|model| {
        if model.repo_id != normalized_repo_id {
            return false;
        }

        let model_revision =
            model
                .revision
                .map(str::trim)
                .and_then(|s| if s.is_empty() { None } else { Some(s) });

        model_revision == normalized_revision
    })
}
