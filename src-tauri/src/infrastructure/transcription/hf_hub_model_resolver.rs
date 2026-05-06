use std::path::PathBuf;

use hf_hub::api::sync::ApiBuilder;
use hf_hub::api::Progress as HfProgress;
use hf_hub::{Cache, Repo, RepoType};

use crate::features::transcription::domain::{
    lookup_supported_transcription_model, ModelRef, ParakeetResolvedPrecision,
    TranscriptionModelKind,
};
use crate::features::transcription::ports::{
    ModelDownloadProgress, ModelResolverPort, ResolveModelOptions, ResolvedModel,
    ResolvedParakeetTdtModel, ResolvedWhisperModel,
};
use crate::shared::error::{AppError, AppResult};

const ENCODER_ONNX: &str = "onnx/encoder_model.onnx";
const DECODER_ONNX: &str = "onnx/decoder_model.onnx";
const DECODER_WITH_PAST_ONNX: &str = "onnx/decoder_with_past_model.onnx";
const CONFIG_JSON: &str = "config.json";
const TOKENIZER_JSON: &str = "tokenizer.json";
const TOKENIZER_CONFIG_JSON: &str = "tokenizer_config.json";
const PARAKEET_TDT_ENCODER_FP32_ONNX: &str = "encoder-model.onnx";
const PARAKEET_TDT_ENCODER_FP32_ONNX_DATA: &str = "encoder-model.onnx.data";
const PARAKEET_TDT_ENCODER_INT8_ONNX: &str = "encoder-model.int8.onnx";
const PARAKEET_TDT_DECODER_JOINT_ONNX: &str = "decoder_joint-model.onnx";
const PARAKEET_TDT_VOCAB_TXT: &str = "vocab.txt";

pub struct HfHubModelResolver {
    api: hf_hub::api::sync::Api,
    cache: Cache,
}

impl HfHubModelResolver {
    pub fn from_env() -> AppResult<Self> {
        let api = ApiBuilder::from_env()
            .build()
            .map_err(|e| AppError::infrastructure("hf-hub api", e.to_string()))?;
        let cache = Cache::from_env();
        Ok(Self { api, cache })
    }
}

impl ModelResolverPort for HfHubModelResolver {
    fn resolve_model(
        &self,
        model: &ModelRef,
        options: ResolveModelOptions,
        on_progress: Option<&(dyn Fn(ModelDownloadProgress) + Send + Sync)>,
    ) -> AppResult<ResolvedModel> {
        let def = lookup_supported_transcription_model(&model.repo_id, model.revision.as_deref())
            .ok_or_else(|| {
            AppError::invalid_input(format!(
                "unsupported transcription model: {}{}",
                model.repo_id,
                model
                    .revision
                    .as_deref()
                    .map(|r| format!("@{r}"))
                    .unwrap_or_default()
            ))
        })?;
        match def.kind {
            TranscriptionModelKind::Whisper => self.resolve_whisper_model(model, on_progress),
            TranscriptionModelKind::ParakeetTdt => {
                let precision = options
                    .parakeet_precision
                    .unwrap_or(ParakeetResolvedPrecision::Quality);
                self.resolve_parakeet_tdt_model(model, precision, on_progress)
            }
        }
    }
}

impl HfHubModelResolver {
    fn resolve_whisper_model(
        &self,
        model: &ModelRef,
        on_progress: Option<&(dyn Fn(ModelDownloadProgress) + Send + Sync)>,
    ) -> AppResult<ResolvedModel> {
        let revision = model.revision.clone().unwrap_or_else(|| "main".to_string());

        let repo = Repo::with_revision(model.repo_id.clone(), RepoType::Model, revision.clone());
        let cache_repo = self.cache.repo(repo.clone());
        let api_repo = self.api.repo(repo);
        let required = |filename: &str| {
            get_or_download_artifact(&cache_repo, &api_repo, filename, true, on_progress).and_then(
                |path| {
                    path.ok_or_else(|| {
                        AppError::infrastructure(
                            "hf-hub download",
                            format!("missing required artifact `{filename}`"),
                        )
                    })
                },
            )
        };
        let optional = |filename: &str| {
            get_or_download_artifact(&cache_repo, &api_repo, filename, false, on_progress)
                .ok()
                .flatten()
        };

        let encoder_model_path = required(ENCODER_ONNX)?;
        let decoder_model_path = required(DECODER_ONNX)?;
        let decoder_with_past_model_path = optional(DECODER_WITH_PAST_ONNX);
        let config_json_path = required(CONFIG_JSON)?;
        let tokenizer_json_path = required(TOKENIZER_JSON)?;
        let tokenizer_config_json_path = optional(TOKENIZER_CONFIG_JSON);

        Ok(ResolvedModel::Whisper(ResolvedWhisperModel {
            repo_id: model.repo_id.clone(),
            revision,
            encoder_model_path,
            decoder_model_path,
            decoder_with_past_model_path,
            config_json_path,
            tokenizer_json_path,
            tokenizer_config_json_path,
        }))
    }

    fn resolve_parakeet_tdt_model(
        &self,
        model: &ModelRef,
        precision: ParakeetResolvedPrecision,
        on_progress: Option<&(dyn Fn(ModelDownloadProgress) + Send + Sync)>,
    ) -> AppResult<ResolvedModel> {
        let revision = model.revision.clone().unwrap_or_else(|| "main".to_string());

        let repo = Repo::with_revision(model.repo_id.clone(), RepoType::Model, revision.clone());
        let cache_repo = self.cache.repo(repo.clone());
        let api_repo = self.api.repo(repo);
        let required = |filename: &str| {
            get_or_download_artifact(&cache_repo, &api_repo, filename, true, on_progress).and_then(
                |path| {
                    path.ok_or_else(|| {
                        AppError::infrastructure(
                            "hf-hub download",
                            format!("missing required artifact `{filename}`"),
                        )
                    })
                },
            )
        };

        let encoder_model_path = match precision {
            ParakeetResolvedPrecision::Quality => {
                let path = required(PARAKEET_TDT_ENCODER_FP32_ONNX)?;
                let _data = required(PARAKEET_TDT_ENCODER_FP32_ONNX_DATA)?;
                path
            }
            ParakeetResolvedPrecision::Balanced => required(PARAKEET_TDT_ENCODER_INT8_ONNX)?,
        };
        let decoder_joint_model_path = required(PARAKEET_TDT_DECODER_JOINT_ONNX)?;
        let vocab_txt_path = required(PARAKEET_TDT_VOCAB_TXT)?;

        Ok(ResolvedModel::ParakeetTdt(ResolvedParakeetTdtModel {
            repo_id: model.repo_id.clone(),
            revision,
            encoder_model_path,
            decoder_joint_model_path,
            vocab_txt_path,
        }))
    }
}

fn get_or_download_artifact(
    cache_repo: &hf_hub::CacheRepo,
    api_repo: &hf_hub::api::sync::ApiRepo,
    filename: &str,
    required: bool,
    on_progress: Option<&(dyn Fn(ModelDownloadProgress) + Send + Sync)>,
) -> AppResult<Option<PathBuf>> {
    if let Some(path) = cache_repo.get(filename) {
        return Ok(Some(path));
    }

    let downloaded = match on_progress {
        Some(cb) => {
            let progress = CallbackProgress::new(filename.to_string(), cb);
            api_repo
                .download_with_progress(filename, progress)
                .map_err(|e| AppError::infrastructure("hf-hub download", e.to_string()))
        }
        None => api_repo
            .download(filename)
            .map_err(|e| AppError::infrastructure("hf-hub download", e.to_string())),
    };

    match downloaded {
        Ok(path) => Ok(Some(path)),
        Err(_) if !required => Ok(None),
        Err(e) => Err(e),
    }
}

struct CallbackProgress<'a> {
    filename: String,
    cb: &'a (dyn Fn(ModelDownloadProgress) + Send + Sync),
    current: u64,
    total: u64,
    initialized: bool,
}

impl<'a> CallbackProgress<'a> {
    fn new(filename: String, cb: &'a (dyn Fn(ModelDownloadProgress) + Send + Sync)) -> Self {
        Self {
            filename,
            cb,
            current: 0,
            total: 0,
            initialized: false,
        }
    }

    fn emit(&self, done: bool) {
        let total = self.total.max(1);
        let percent = ((self.current as f64 / total as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8;
        (self.cb)(ModelDownloadProgress {
            filename: self.filename.clone(),
            current_size: self.current,
            total_size: self.total,
            percent,
            done,
        });
    }
}

impl HfProgress for CallbackProgress<'_> {
    fn init(&mut self, size: usize, _filename: &str) {
        self.total = size as u64;
        self.current = 0;
        self.initialized = true;
        self.emit(false);
    }

    fn update(&mut self, size: usize) {
        if !self.initialized {
            self.total = 0;
            self.current = 0;
            self.initialized = true;
        }
        self.current = self.current.saturating_add(size as u64);
        self.emit(false);
    }

    fn finish(&mut self) {
        self.emit(true);
    }
}
