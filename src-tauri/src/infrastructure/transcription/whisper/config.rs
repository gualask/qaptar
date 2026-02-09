use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;
use tokenizers::Tokenizer;

use crate::shared::error::{AppError, AppResult};

const fn default_true() -> bool {
    true
}

pub const TASK_TRANSCRIBE_ID: i64 = 50359;

#[derive(Debug, Clone, Deserialize)]
pub struct WhisperConfig {
    pub num_mel_bins: i64,
    pub decoder_start_token_id: i64,
    pub eos_token_id: i64,
    #[serde(default = "default_true")]
    pub is_multilingual: bool,
    #[serde(default)]
    pub no_timestamps_token_id: Option<i64>,
    #[serde(default)]
    pub lang_to_id: HashMap<String, i64>,
}

impl WhisperConfig {
    pub fn load(path: &Path) -> AppResult<Self> {
        let s = std::fs::read_to_string(path)
            .map_err(|e| AppError::io_path("read config.json", path, e))?;
        serde_json::from_str(&s)
            .map_err(|e| AppError::invalid_input(format!("invalid config.json: {e}")))
    }

    pub fn try_populate_lang_to_id_from_tokenizer_config(
        &mut self,
        path: Option<&Path>,
    ) -> AppResult<()> {
        if !self.lang_to_id.is_empty() {
            return Ok(());
        }
        let Some(path) = path else {
            return Ok(());
        };

        let s = std::fs::read_to_string(path)
            .map_err(|e| AppError::io_path("read tokenizer_config.json", path, e))?;
        let v: serde_json::Value = serde_json::from_str(&s)
            .map_err(|e| AppError::invalid_input(format!("invalid tokenizer_config.json: {e}")))?;

        let Some(added_tokens) = v.get("added_tokens").and_then(|x| x.as_array()) else {
            return Ok(());
        };

        for token in added_tokens {
            let Some(content) = token.get("content").and_then(|x| x.as_str()) else {
                continue;
            };
            let Some(id) = token.get("id").and_then(|x| x.as_i64()) else {
                continue;
            };
            if content.starts_with("<|")
                && content.ends_with("|>")
                && content.len() >= 4
                && content.len() <= 6
            {
                self.lang_to_id.insert(content.to_string(), id);
            }
        }

        Ok(())
    }

    pub fn try_populate_lang_to_id_from_tokenizer_vocab(&mut self, tokenizer: &Tokenizer) {
        if !self.lang_to_id.is_empty() {
            return;
        }

        // `get_vocab(true)` includes added tokens; language tokens are usually present as
        // `<|xx|>` (2-letter) or `<|xxx|>` (3-letter) forms.
        for (token, id) in tokenizer.get_vocab(true) {
            if token.starts_with("<|")
                && token.ends_with("|>")
                && token.len() >= 4
                && token.len() <= 6
            {
                self.lang_to_id.insert(token, i64::from(id));
            }
        }
    }

    pub fn init_tokens(
        &self,
        language: Option<&str>,
        _task: WhisperTask,
        return_timestamps: bool,
    ) -> AppResult<Vec<i64>> {
        let mut tokens = vec![self.decoder_start_token_id];

        if self.is_multilingual {
            // If the user doesn't specify a language, do not force one: let the model
            // autodetect (common Whisper behavior).
            if let Some(lang) = language.map(|s| s.trim()).filter(|s| !s.is_empty()) {
                let lang_code = lang.to_lowercase();
                let lang_token = format!("<|{lang_code}|>");
                let id = self.lang_to_id.get(&lang_token).ok_or_else(|| {
                    AppError::invalid_input(format!(
                        "language token not found in tokenizer vocab: {lang_token}"
                    ))
                })?;
                tokens.push(*id);
            }
        }

        tokens.push(TASK_TRANSCRIBE_ID);

        if !return_timestamps {
            if let Some(id) = self.no_timestamps_token_id {
                tokens.push(id);
            }
        }

        Ok(tokens)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum WhisperTask {
    Transcribe,
}
