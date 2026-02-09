use std::collections::HashMap;
use std::sync::Mutex;

use ndarray::Axis;
use ort::session::builder::GraphOptimizationLevel;
use ort::{ep, session::Session, session::SessionInputValue, value::Tensor};
use tokenizers::Tokenizer;

use crate::features::transcription::domain::Transcript;
use crate::features::transcription::ports::{
    ResolvedWhisperModel, TranscriptionEnginePort, TranscriptionEngineRequest,
    TranscriptionEngineResponse,
};
use crate::shared::error::{AppError, AppResult};

use super::whisper::config::{WhisperConfig, WhisperTask};
use super::whisper::feature_extractor::WhisperFeatureExtractor;
use super::whisper::timestamps::parse_segments_from_tokens;

pub struct OrtWhisperEngine {
    models: Mutex<HashMap<String, LoadedModel>>,
}

impl OrtWhisperEngine {
    pub fn new() -> Self {
        Self {
            models: Mutex::new(HashMap::new()),
        }
    }

    pub fn clear_cache(&self) {
        self.models.lock().unwrap().clear();
    }
}

impl Default for OrtWhisperEngine {
    fn default() -> Self {
        Self::new()
    }
}

struct LoadedModel {
    encoder: Session,
    decoder: Session,
    config: WhisperConfig,
    tokenizer: Tokenizer,
    extractor: WhisperFeatureExtractor,
}

impl TranscriptionEnginePort for OrtWhisperEngine {
    fn transcribe(
        &self,
        req: TranscriptionEngineRequest<'_>,
    ) -> AppResult<TranscriptionEngineResponse> {
        let key = format!("{}@{}", req.model.repo_id, req.model.revision);

        // Load/cache model artifacts.
        if !self.models.lock().unwrap().contains_key(&key) {
            let loaded = load_model(req.model)?;
            self.models.lock().unwrap().insert(key.clone(), loaded);
        }

        let mut models = self.models.lock().unwrap();
        let model = models.get_mut(&key).expect("inserted above");

        // 1) feature extraction: [1, n_mels, 3000]
        let input_features = model.extractor.extract(req.audio_16khz_mono_f32);

        // 2) encoder
        let encoder_input_name: String = model
            .encoder
            .inputs()
            .first()
            .map(|o| o.name().to_string())
            .unwrap_or_else(|| "input_features".to_string());

        let (b, m, f) = input_features.dim();
        let (raw, offset) = input_features.into_raw_vec_and_offset();
        if offset.unwrap_or(0) != 0 {
            return Err(AppError::infrastructure(
                "whisper features",
                "unexpected ndarray offset (non-contiguous)".to_string(),
            ));
        }
        let encoder_tensor = Tensor::from_array(([b, m, f], raw.into_boxed_slice()))
            .map_err(|e| AppError::infrastructure("ort encoder input", e.to_string()))?
            .into_dyn();

        let encoder_inputs: Vec<(std::borrow::Cow<'_, str>, SessionInputValue<'_>)> =
            vec![(encoder_input_name.into(), encoder_tensor.into())];

        let encoder_outputs = model
            .encoder
            .run(encoder_inputs)
            .map_err(|e| AppError::infrastructure("ort encoder run", e.to_string()))?;

        let encoder_hidden = encoder_outputs.get("last_hidden_state").ok_or_else(|| {
            AppError::infrastructure(
                "ort encoder output",
                "missing last_hidden_state".to_string(),
            )
        })?;

        // 3) decoder: greedy (no KV cache yet)
        let init_tokens = model.config.init_tokens(
            req.options.language.as_deref(),
            WhisperTask::Transcribe,
            req.options.return_timestamps,
        )?;

        let generated = greedy_decode(
            &mut model.decoder,
            &model.config,
            encoder_hidden,
            init_tokens,
            req.options.max_new_tokens,
            req.should_cancel,
        )?;

        let segments = req
            .options
            .return_timestamps
            .then(|| parse_segments_from_tokens(&generated, &model.tokenizer))
            .flatten();

        let text = if req.options.return_timestamps {
            if let Some(segs) = segments.as_ref() {
                let mut merged = String::new();
                for s in segs {
                    merged.push_str(&s.text);
                }
                merged.trim().to_string()
            } else {
                strip_whisper_control_tokens(&decode_tokens(&model.tokenizer, &generated))
            }
        } else {
            decode_tokens(&model.tokenizer, &generated)
        };

        Ok(TranscriptionEngineResponse {
            transcript: Transcript { text, segments },
        })
    }

    fn clear_model_cache(&self) {
        self.clear_cache();
    }
}

fn load_model(model: &ResolvedWhisperModel) -> AppResult<LoadedModel> {
    let mut config = WhisperConfig::load(&model.config_json_path)?;

    let tokenizer = Tokenizer::from_file(&model.tokenizer_json_path)
        .map_err(|e| AppError::invalid_input(format!("failed to load tokenizer.json: {e}")))?;

    // Populate language tokens for multilingual models.
    // Prefer explicit mapping from tokenizer_config.json when available, otherwise fall back
    // to scanning tokenizer vocab (works for most HF Whisper tokenizers).
    config.try_populate_lang_to_id_from_tokenizer_config(
        model.tokenizer_config_json_path.as_deref(),
    )?;
    config.try_populate_lang_to_id_from_tokenizer_vocab(&tokenizer);

    let num_mel_bins = usize::try_from(config.num_mel_bins)
        .map_err(|_| AppError::invalid_input("config.num_mel_bins invalid"))?;
    let extractor = WhisperFeatureExtractor::new(num_mel_bins)?;

    let (encoder, decoder) = create_sessions(model)?;

    Ok(LoadedModel {
        encoder,
        decoder,
        config,
        tokenizer,
        extractor,
    })
}

fn create_sessions(model: &ResolvedWhisperModel) -> AppResult<(Session, Session)> {
    let mut builder = Session::builder()
        .map_err(|e| AppError::infrastructure("ort session builder", e.to_string()))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| AppError::infrastructure("ort optimization", e.to_string()))?
        .with_parallel_execution(true)
        .map_err(|e| AppError::infrastructure("ort parallel execution", e.to_string()))?;

    #[cfg(target_os = "windows")]
    {
        let dml = ep::DirectML::default().with_device_id(0).build();
        let cpu = ep::CPU::default().build();

        builder = match builder.clone().with_execution_providers([dml, cpu]) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("DirectML EP init failed, falling back to CPU: {e}");
                builder
                    .with_execution_providers([ep::CPU::default().build()])
                    .map_err(|e| {
                        AppError::infrastructure("ort execution providers", e.to_string())
                    })?
            }
        };
    }

    #[cfg(not(target_os = "windows"))]
    {
        builder = builder
            .with_execution_providers([ep::CPU::default().build()])
            .map_err(|e| AppError::infrastructure("ort execution providers", e.to_string()))?;
    }

    let encoder = builder
        .clone()
        .commit_from_file(&model.encoder_model_path)
        .map_err(|e| AppError::infrastructure("ort load encoder", e.to_string()))?;

    let decoder = builder
        .commit_from_file(&model.decoder_model_path)
        .map_err(|e| AppError::infrastructure("ort load decoder", e.to_string()))?;

    Ok((encoder, decoder))
}

fn greedy_decode(
    decoder: &mut Session,
    config: &WhisperConfig,
    encoder_hidden_states: &ort::value::DynValue,
    mut decoder_input_ids: Vec<i64>,
    max_new_tokens: usize,
    should_cancel: Option<&(dyn Fn() -> bool + Send + Sync)>,
) -> AppResult<Vec<i64>> {
    let mut generated: Vec<i64> = Vec::new();

    for _ in 0..max_new_tokens {
        if should_cancel.is_some_and(|f| f()) {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        let input_ids = Tensor::from_array((
            [1usize, decoder_input_ids.len()],
            decoder_input_ids.clone().into_boxed_slice(),
        ))
        .map_err(|e| AppError::infrastructure("ort decoder input_ids", e.to_string()))?
        .into_dyn();

        let decoder_inputs: Vec<(std::borrow::Cow<'_, str>, SessionInputValue<'_>)> = vec![
            ("encoder_hidden_states".into(), encoder_hidden_states.into()),
            ("input_ids".into(), input_ids.into()),
        ];

        let outputs = decoder
            .run(decoder_inputs)
            .map_err(|e| AppError::infrastructure("ort decoder run", e.to_string()))?;

        if should_cancel.is_some_and(|f| f()) {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        let logits = outputs.get("logits").ok_or_else(|| {
            AppError::infrastructure("ort decoder output", "missing logits".to_string())
        })?;

        let logits_view = logits
            .try_extract_array::<f32>()
            .map_err(|e| AppError::infrastructure("ort extract logits", e.to_string()))?;
        let next_logits =
            logits_view.index_axis(Axis(1), logits_view.len_of(Axis(1)).saturating_sub(1));
        let next = next_logits
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i64::try_from(i).unwrap_or(0))
            .unwrap_or(0);

        if next == config.eos_token_id {
            break;
        }

        generated.push(next);
        decoder_input_ids.push(next);
    }

    Ok(generated)
}

fn decode_tokens(tokenizer: &Tokenizer, tokens: &[i64]) -> String {
    let mut ids: Vec<u32> = Vec::with_capacity(tokens.len());
    for &t in tokens {
        if let Ok(u) = u32::try_from(t) {
            ids.push(u);
        }
    }
    tokenizer
        .decode(&ids, true)
        .unwrap_or_else(|_| String::new())
}

fn strip_whisper_control_tokens(s: &str) -> String {
    // Whisper tokenizers often decode timestamp/control tokens as literal `<|...|>` strings.
    // For UI/exports we want human-readable text, so drop those sequences.
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;

    while let Some(rel_start) = s[i..].find("<|") {
        let start = i + rel_start;
        out.push_str(&s[i..start]);
        let after = start + 2;
        if let Some(rel_end) = s[after..].find("|>") {
            i = after + rel_end + 2;
        } else {
            // No closing delimiter: drop the rest.
            return out;
        }
    }

    out.push_str(&s[i..]);
    out
}
