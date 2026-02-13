use crate::features::transcription::domain::{
    lookup_supported_transcription_model_by_repo_id, TranscriptionModelKind,
};

#[derive(Debug, Clone, Copy)]
pub struct WhisperModelProfile {
    pub kv_cache: KvCacheProfile,
}

#[derive(Debug, Clone, Copy)]
pub struct KvCacheProfile {
    pub supported_required_extra_inputs: &'static [&'static str],
    pub ignore_unknown_optional_inputs: bool,
}

const KV_CACHE_STANDARD: KvCacheProfile = KvCacheProfile {
    supported_required_extra_inputs: &[],
    ignore_unknown_optional_inputs: true,
};

const DEFAULT_WHISPER_PROFILE: WhisperModelProfile = WhisperModelProfile {
    kv_cache: KV_CACHE_STANDARD,
};

pub fn lookup_whisper_model_profile(repo_id: &str) -> Option<WhisperModelProfile> {
    let model = lookup_supported_transcription_model_by_repo_id(repo_id)?;
    (model.kind == TranscriptionModelKind::Whisper).then_some(DEFAULT_WHISPER_PROFILE)
}
