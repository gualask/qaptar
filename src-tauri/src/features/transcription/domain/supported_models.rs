#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptionModelKind {
    ParakeetTdt,
}

#[derive(Debug, Clone, Copy)]
pub struct SupportedTranscriptionModelDef {
    pub id: &'static str,
    pub label: &'static str,
    pub sublabel: &'static str,
    pub repo_id: &'static str,
    pub revision: Option<&'static str>,
    pub kind: TranscriptionModelKind,
}

pub const SUPPORTED_TRANSCRIPTION_MODELS: [SupportedTranscriptionModelDef; 1] = [
    SupportedTranscriptionModelDef {
        id: "parakeet-tdt",
        label: "Parakeet TDT",
        sublabel: "Multilingual (incl. Italian), no language hint needed",
        repo_id: "istupakov/parakeet-tdt-0.6b-v3-onnx",
        revision: None,
        kind: TranscriptionModelKind::ParakeetTdt,
    },
];

pub fn supported_transcription_models() -> &'static [SupportedTranscriptionModelDef] {
    &SUPPORTED_TRANSCRIPTION_MODELS
}

pub fn lookup_supported_transcription_model(
    repo_id: &str,
    revision: Option<&str>,
) -> Option<SupportedTranscriptionModelDef> {
    let normalized_repo_id = repo_id.trim();
    let normalized_revision =
        revision
            .map(str::trim)
            .and_then(|s| if s.is_empty() { None } else { Some(s) });

    SUPPORTED_TRANSCRIPTION_MODELS
        .iter()
        .copied()
        .find(|model| {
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

pub fn lookup_supported_transcription_model_by_repo_id(
    repo_id: &str,
) -> Option<SupportedTranscriptionModelDef> {
    let normalized_repo_id = repo_id.trim();
    SUPPORTED_TRANSCRIPTION_MODELS
        .iter()
        .copied()
        .find(|model| model.repo_id == normalized_repo_id)
}

pub fn is_supported_transcription_repo_id(repo_id: &str) -> bool {
    let normalized_repo_id = repo_id.trim();
    SUPPORTED_TRANSCRIPTION_MODELS
        .iter()
        .any(|model| model.repo_id == normalized_repo_id)
}

pub fn is_supported_transcription_model(repo_id: &str, revision: Option<&str>) -> bool {
    lookup_supported_transcription_model(repo_id, revision).is_some()
}

