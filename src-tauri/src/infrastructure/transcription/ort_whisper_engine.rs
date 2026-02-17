use std::collections::HashMap;
use std::sync::Mutex;

use ndarray::Axis;
use ort::{
    session::Session, session::SessionInputValue, value::DynValue, value::Tensor, value::ValueType,
};
use tokenizers::Tokenizer;

use crate::features::transcription::domain::Transcript;
use crate::features::transcription::ports::{
    ResolvedModel, ResolvedWhisperModel, TranscriptionEnginePort, TranscriptionEngineRequest,
    TranscriptionEngineResponse,
};
use crate::shared::error::{AppError, AppResult};

use super::ort_session::{create_default_session_builder_limited, load_session};
use super::whisper::config::{WhisperConfig, WhisperTask};
use super::whisper::feature_extractor::WhisperFeatureExtractor;
use super::whisper::model_profile::{lookup_whisper_model_profile, WhisperModelProfile};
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
    repo_id: String,
    encoder: Session,
    decoder: Session,
    decoder_with_past: Option<Session>,
    kv_cache_profile: Option<WhisperModelProfile>,
    kv_cache_warned_optional_unknown_inputs: bool,
    pending_warnings: Vec<String>,
    config: WhisperConfig,
    tokenizer: Tokenizer,
    extractor: WhisperFeatureExtractor,
}

struct GreedyDecodeResult {
    tokens: Vec<i64>,
    cache_failed: bool,
}

struct DecoderWithPastInputMeta {
    name: String,
    optional: bool,
}

struct GreedyDecodeCommon<'a> {
    decoder: &'a mut Session,
    model_repo_id: &'a str,
    warned_optional_unknown_inputs: &'a mut bool,
    warnings: &'a mut Vec<String>,
    config: &'a WhisperConfig,
    encoder_hidden_states: &'a DynValue,
    max_new_tokens: usize,
    should_cancel: Option<&'a (dyn Fn() -> bool + Send + Sync)>,
}

struct GreedyDecodeArgs<'a> {
    common: GreedyDecodeCommon<'a>,
    decoder_with_past: Option<&'a mut Session>,
    kv_cache_profile: Option<WhisperModelProfile>,
    decoder_input_ids: Vec<i64>,
}

struct GreedyDecodeWithPastCtx<'a> {
    decoder_with_past: &'a mut Session,
    kv_cache_profile: WhisperModelProfile,
}

impl TranscriptionEnginePort for OrtWhisperEngine {
    fn transcribe(
        &self,
        req: TranscriptionEngineRequest<'_>,
    ) -> AppResult<TranscriptionEngineResponse> {
        let model = match req.model {
            ResolvedModel::Whisper(model) => model,
            _ => {
                return Err(AppError::invalid_input(
                    "Whisper engine received a non-Whisper model",
                ));
            }
        };
        let key = format!(
            "{}@{}#cpu={}",
            model.repo_id, model.revision, req.options.cpu_threads
        );

        // Load/cache model artifacts.
        if !self.models.lock().unwrap().contains_key(&key) {
            let loaded = load_model(model, req.options.cpu_threads)?;
            self.models.lock().unwrap().insert(key.clone(), loaded);
        }

        let mut models = self.models.lock().unwrap();
        let model = models.get_mut(&key).expect("inserted above");
        let mut warnings = std::mem::take(&mut model.pending_warnings);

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

        let decode = {
            let decoder = &mut model.decoder;
            let decoder_with_past = model.decoder_with_past.as_mut();
            let warned_optional_unknown_inputs = &mut model.kv_cache_warned_optional_unknown_inputs;
            greedy_decode(GreedyDecodeArgs {
                common: GreedyDecodeCommon {
                    decoder,
                    model_repo_id: &model.repo_id,
                    warned_optional_unknown_inputs,
                    warnings: &mut warnings,
                    config: &model.config,
                    encoder_hidden_states: encoder_hidden,
                    max_new_tokens: req.options.max_new_tokens,
                    should_cancel: req.should_cancel,
                },
                decoder_with_past,
                kv_cache_profile: model.kv_cache_profile,
                decoder_input_ids: init_tokens,
            })?
        };
        if decode.cache_failed {
            // Avoid retrying the failing cache path on every next chunk/run for this loaded model.
            model.decoder_with_past = None;
            eprintln!("decoder_with_past disabled for this model after runtime failure");
            warnings.push(format!(
                "decoder_with_past disabled for model `{}` after runtime failure; using no-cache decode",
                model.repo_id
            ));
        }
        let generated = decode.tokens;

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
            warnings,
        })
    }

    fn clear_model_cache(&self) {
        self.clear_cache();
    }
}

fn load_model(model: &ResolvedWhisperModel, cpu_threads: u16) -> AppResult<LoadedModel> {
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

    let (encoder, decoder, decoder_with_past) = create_sessions(model, cpu_threads)?;
    let kv_cache_profile = lookup_whisper_model_profile(&model.repo_id);
    let mut pending_warnings = Vec::new();
    if kv_cache_profile.is_none() {
        let message = format!(
            "no KV-cache model profile configured for `{}`; decoder_with_past disabled",
            model.repo_id
        );
        eprintln!("{message}");
        pending_warnings.push(message);
    }

    Ok(LoadedModel {
        repo_id: model.repo_id.clone(),
        encoder,
        decoder,
        decoder_with_past,
        kv_cache_profile,
        kv_cache_warned_optional_unknown_inputs: false,
        pending_warnings,
        config,
        tokenizer,
        extractor,
    })
}

fn create_sessions(
    model: &ResolvedWhisperModel,
    cpu_threads: u16,
) -> AppResult<(Session, Session, Option<Session>)> {
    let builder = create_default_session_builder_limited(cpu_threads)?;
    let encoder = load_session(&builder, &model.encoder_model_path)
        .map_err(|e| AppError::infrastructure("ort load encoder", e.to_string()))?;
    let decoder = load_session(&builder, &model.decoder_model_path)
        .map_err(|e| AppError::infrastructure("ort load decoder", e.to_string()))?;

    let decoder_with_past = match model.decoder_with_past_model_path.as_ref() {
        Some(path) => match load_session(&builder, path) {
            Ok(session) => Some(session),
            Err(e) => {
                eprintln!("decoder_with_past not available, falling back to no-cache decode: {e}");
                None
            }
        },
        None => None,
    };

    Ok((encoder, decoder, decoder_with_past))
}

fn greedy_decode(args: GreedyDecodeArgs<'_>) -> AppResult<GreedyDecodeResult> {
    let GreedyDecodeArgs {
        common,
        decoder_with_past,
        kv_cache_profile,
        decoder_input_ids,
    } = args;
    let GreedyDecodeCommon {
        decoder,
        model_repo_id,
        warned_optional_unknown_inputs,
        warnings,
        config,
        encoder_hidden_states,
        max_new_tokens,
        should_cancel,
    } = common;

    if decoder_with_past.is_some() && kv_cache_profile.is_none() {
        eprintln!(
            "decoder_with_past disabled: missing KV profile for model `{}`",
            model_repo_id
        );
        warnings.push(format!(
            "decoder_with_past disabled for model `{model_repo_id}`: missing KV-cache profile"
        ));
        let tokens = greedy_decode_no_cache(
            decoder,
            config,
            encoder_hidden_states,
            decoder_input_ids,
            max_new_tokens,
            should_cancel,
        )?;
        return Ok(GreedyDecodeResult {
            tokens,
            cache_failed: true,
        });
    }

    if let Some(decoder_with_past) = decoder_with_past {
        match greedy_decode_with_past(
            GreedyDecodeCommon {
                decoder,
                model_repo_id,
                warned_optional_unknown_inputs,
                warnings,
                config,
                encoder_hidden_states,
                max_new_tokens,
                should_cancel,
            },
            GreedyDecodeWithPastCtx {
                decoder_with_past,
                kv_cache_profile: kv_cache_profile.expect("checked above"),
            },
            decoder_input_ids.clone(),
        ) {
            Ok(tokens) => {
                return Ok(GreedyDecodeResult {
                    tokens,
                    cache_failed: false,
                });
            }
            Err(e) => {
                if matches!(e, AppError::Cancelled { .. }) {
                    return Err(e);
                }
                eprintln!("decoder_with_past decode failed, retrying without cache: {e}");
                warnings.push(format!(
                    "decoder_with_past failed for model `{model_repo_id}`, retrying without cache: {e}"
                ));
                let tokens = greedy_decode_no_cache(
                    decoder,
                    config,
                    encoder_hidden_states,
                    decoder_input_ids,
                    max_new_tokens,
                    should_cancel,
                )?;
                return Ok(GreedyDecodeResult {
                    tokens,
                    cache_failed: true,
                });
            }
        }
    }

    let tokens = greedy_decode_no_cache(
        decoder,
        config,
        encoder_hidden_states,
        decoder_input_ids,
        max_new_tokens,
        should_cancel,
    )?;
    Ok(GreedyDecodeResult {
        tokens,
        cache_failed: false,
    })
}

fn greedy_decode_no_cache(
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

        let next = next_token_from_outputs(&outputs)?;

        if next == config.eos_token_id {
            break;
        }

        generated.push(next);
        decoder_input_ids.push(next);
    }

    Ok(generated)
}

fn greedy_decode_with_past(
    common: GreedyDecodeCommon<'_>,
    ctx: GreedyDecodeWithPastCtx<'_>,
    decoder_input_ids: Vec<i64>,
) -> AppResult<Vec<i64>> {
    let GreedyDecodeWithPastCtx {
        decoder_with_past,
        kv_cache_profile,
    } = ctx;
    let GreedyDecodeCommon {
        decoder,
        model_repo_id,
        warned_optional_unknown_inputs,
        warnings,
        config,
        encoder_hidden_states,
        max_new_tokens,
        should_cancel,
    } = common;

    if max_new_tokens == 0 {
        return Ok(Vec::new());
    }

    if should_cancel.is_some_and(|f| f()) {
        return Err(AppError::cancelled("transcription cancelled"));
    }

    // First step uses the base decoder to bootstrap present.* cache tensors.
    let first_input_ids = Tensor::from_array((
        [1usize, decoder_input_ids.len()],
        decoder_input_ids.into_boxed_slice(),
    ))
    .map_err(|e| AppError::infrastructure("ort decoder input_ids", e.to_string()))?
    .into_dyn();

    let first_inputs: Vec<(std::borrow::Cow<'_, str>, SessionInputValue<'_>)> = vec![
        ("encoder_hidden_states".into(), encoder_hidden_states.into()),
        ("input_ids".into(), first_input_ids.into()),
    ];

    let first_outputs = decoder
        .run(first_inputs)
        .map_err(|e| AppError::infrastructure("ort decoder run", e.to_string()))?;

    if should_cancel.is_some_and(|f| f()) {
        return Err(AppError::cancelled("transcription cancelled"));
    }

    let mut kv_cache = collect_present_outputs(&first_outputs)?;
    if kv_cache.is_empty() {
        return Err(AppError::infrastructure(
            "ort decoder_with_past",
            "no present.* outputs available for cache bootstrap".to_string(),
        ));
    }

    let mut generated: Vec<i64> = Vec::new();
    let mut next = next_token_from_outputs(&first_outputs)?;
    if next == config.eos_token_id {
        return Ok(generated);
    }
    generated.push(next);

    let with_past_input_meta: Vec<DecoderWithPastInputMeta> = decoder_with_past
        .inputs()
        .iter()
        .map(|input| DecoderWithPastInputMeta {
            name: input.name().to_string(),
            optional: matches!(input.dtype(), ValueType::Optional(_)),
        })
        .collect();
    let optional_unknown_inputs = validate_decoder_with_past_signature(
        model_repo_id,
        kv_cache_profile,
        &with_past_input_meta,
    )?;
    if !optional_unknown_inputs.is_empty() && !*warned_optional_unknown_inputs {
        let message = format!(
            "decoder_with_past optional inputs ignored for model `{}`: {}",
            model_repo_id,
            optional_unknown_inputs.join(", ")
        );
        eprintln!("{message}");
        warnings.push(message);
        *warned_optional_unknown_inputs = true;
    }

    for _ in 1..max_new_tokens {
        if should_cancel.is_some_and(|f| f()) {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        let with_past_inputs = decoder_with_past_inputs(
            &with_past_input_meta,
            encoder_hidden_states,
            next,
            &kv_cache,
            model_repo_id,
            kv_cache_profile,
        )?;

        let outputs = decoder_with_past
            .run(with_past_inputs)
            .map_err(|e| AppError::infrastructure("ort decoder_with_past run", e.to_string()))?;

        if should_cancel.is_some_and(|f| f()) {
            return Err(AppError::cancelled("transcription cancelled"));
        }

        merge_present_outputs(&mut kv_cache, &outputs)?;

        next = next_token_from_outputs(&outputs)?;
        if next == config.eos_token_id {
            break;
        }

        generated.push(next);
    }

    Ok(generated)
}

fn decoder_with_past_inputs<'a>(
    input_meta: &'a [DecoderWithPastInputMeta],
    encoder_hidden_states: &'a DynValue,
    next_token: i64,
    kv_cache: &'a HashMap<String, DynValue>,
    model_repo_id: &str,
    kv_cache_profile: WhisperModelProfile,
) -> AppResult<Vec<(std::borrow::Cow<'a, str>, SessionInputValue<'a>)>> {
    let mut inputs: Vec<(std::borrow::Cow<'a, str>, SessionInputValue<'a>)> =
        Vec::with_capacity(input_meta.len());

    let input_ids = Tensor::from_array(([1usize, 1usize], vec![next_token].into_boxed_slice()))
        .map_err(|e| AppError::infrastructure("ort decoder_with_past input_ids", e.to_string()))?
        .into_dyn();
    let mut input_ids = Some(input_ids);

    for input in input_meta {
        let input_name = input.name.as_str();
        match input_name {
            "input_ids" => {
                let value = input_ids.take().ok_or_else(|| {
                    AppError::infrastructure(
                        "ort decoder_with_past input_ids",
                        "duplicate input_ids entry".to_string(),
                    )
                })?;
                inputs.push((input_name.into(), value.into()));
            }
            "encoder_hidden_states" => {
                inputs.push((input_name.into(), encoder_hidden_states.into()));
            }
            name if name.starts_with("past_key_values.") => {
                let present_name = name.replacen("past_key_values.", "present.", 1);
                let value = kv_cache.get(&present_name).ok_or_else(|| {
                    AppError::infrastructure(
                        "ort decoder_with_past cache",
                        format!("missing cached tensor `{present_name}`"),
                    )
                })?;
                inputs.push((input_name.into(), value.into()));
            }
            name if is_supported_required_extra_input(kv_cache_profile, name) => {
                return Err(AppError::infrastructure(
                    "ort decoder_with_past input",
                    format!(
                        "model `{model_repo_id}` declares extra input `{name}` but no binding is implemented"
                    ),
                ));
            }
            _ if input.optional && kv_cache_profile.kv_cache.ignore_unknown_optional_inputs => {
                // Some exported ONNX variants may expose extra optional controls.
                // Ignore unknown inputs and let ORT validate only required ones.
            }
            _ => {
                return Err(AppError::infrastructure(
                    "ort decoder_with_past input",
                    format!("unsupported input `{input_name}` for model `{model_repo_id}`"),
                ));
            }
        }
    }

    Ok(inputs)
}

fn collect_present_outputs(
    outputs: &ort::session::SessionOutputs<'_>,
) -> AppResult<HashMap<String, DynValue>> {
    let mut out = HashMap::new();
    for (name, value) in outputs {
        if name.starts_with("present.") {
            let owned = value.try_upgrade().map_err(|_| {
                AppError::infrastructure(
                    "ort decoder cache",
                    format!("failed to upgrade output `{name}`"),
                )
            })?;
            out.insert(name.to_string(), owned.into_dyn());
        }
    }
    Ok(out)
}

fn merge_present_outputs(
    kv_cache: &mut HashMap<String, DynValue>,
    outputs: &ort::session::SessionOutputs<'_>,
) -> AppResult<()> {
    for (name, value) in outputs {
        if name.starts_with("present.") {
            let owned = value.try_upgrade().map_err(|_| {
                AppError::infrastructure(
                    "ort decoder_with_past cache",
                    format!("failed to upgrade output `{name}`"),
                )
            })?;
            kv_cache.insert(name.to_string(), owned.into_dyn());
        }
    }
    Ok(())
}

fn validate_decoder_with_past_signature(
    model_repo_id: &str,
    kv_cache_profile: WhisperModelProfile,
    input_meta: &[DecoderWithPastInputMeta],
) -> AppResult<Vec<String>> {
    let mut has_input_ids = false;
    let mut has_encoder_hidden_states = false;
    let mut optional_unknown_inputs: Vec<String> = Vec::new();

    for input in input_meta {
        let name = input.name.as_str();
        match name {
            "input_ids" => has_input_ids = true,
            "encoder_hidden_states" => has_encoder_hidden_states = true,
            name if name.starts_with("past_key_values.") => {}
            name if is_supported_required_extra_input(kv_cache_profile, name) => {}
            _ if input.optional && kv_cache_profile.kv_cache.ignore_unknown_optional_inputs => {
                optional_unknown_inputs.push(name.to_string());
            }
            _ => {
                return Err(AppError::infrastructure(
                    "ort decoder_with_past signature",
                    format!("unsupported input `{name}` for model `{model_repo_id}`"),
                ));
            }
        }
    }

    if !has_input_ids {
        return Err(AppError::infrastructure(
            "ort decoder_with_past signature",
            format!("missing required input `input_ids` for model `{model_repo_id}`"),
        ));
    }
    if !has_encoder_hidden_states {
        return Err(AppError::infrastructure(
            "ort decoder_with_past signature",
            format!("missing required input `encoder_hidden_states` for model `{model_repo_id}`"),
        ));
    }

    Ok(optional_unknown_inputs)
}

fn is_supported_required_extra_input(kv_cache_profile: WhisperModelProfile, name: &str) -> bool {
    kv_cache_profile
        .kv_cache
        .supported_required_extra_inputs
        .contains(&name)
}

fn next_token_from_outputs(outputs: &ort::session::SessionOutputs<'_>) -> AppResult<i64> {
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

    Ok(next)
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
