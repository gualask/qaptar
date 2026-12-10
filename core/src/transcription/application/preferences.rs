use std::sync::{Arc, Mutex};

use crate::shared::kernel::error::AppResult;
use crate::transcription::application::ports::TranscriptionPreferencesPort;
use crate::transcription::domain::{DEFAULT_LANGUAGE, LANGUAGES, TranscriptionOptions};

/// The transcription defaults, kept in memory and saved on every change.
pub struct TranscriptionPreferences {
    port: Arc<dyn TranscriptionPreferencesPort>,
    current: Mutex<TranscriptionOptions>,
}

impl TranscriptionPreferences {
    /// Reads the saved defaults and writes them back.
    pub fn load(port: Arc<dyn TranscriptionPreferencesPort>) -> AppResult<Self> {
        let current = normalized(port.load());
        port.save(&current)?;
        Ok(Self {
            port,
            current: Mutex::new(current),
        })
    }

    pub fn get(&self) -> TranscriptionOptions {
        self.current.lock().unwrap().clone()
    }

    pub fn set(&self, next: TranscriptionOptions) -> AppResult<()> {
        let next = normalized(next);
        let mut current = self.current.lock().unwrap();
        self.port.save(&next)?;
        *current = next;
        Ok(())
    }

    pub fn reset(&self) -> AppResult<TranscriptionOptions> {
        self.set(TranscriptionOptions::default())?;
        Ok(self.get())
    }
}

/// The options with a language Cohere knows: an unknown one, from an edited
/// `config.json`, becomes the default.
fn normalized(options: TranscriptionOptions) -> TranscriptionOptions {
    let language = options.language.trim().to_lowercase();
    let language = if LANGUAGES.contains(&language.as_str()) {
        language
    } else {
        DEFAULT_LANGUAGE.to_string()
    };
    TranscriptionOptions {
        language,
        ..options
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::domain::TranscriptionModel;

    #[test]
    fn the_default_is_cohere_in_italian() {
        let options = TranscriptionOptions::default();
        assert_eq!(options.model, TranscriptionModel::Cohere);
        assert_eq!(options.language, "it");
    }

    #[test]
    fn an_unknown_language_falls_back_to_italian() {
        let normalized = |language: &str| {
            normalized(TranscriptionOptions {
                language: language.into(),
                ..TranscriptionOptions::default()
            })
            .language
        };
        assert_eq!(normalized(" EN "), "en");
        assert_eq!(normalized("xx"), "it");
        assert_eq!(normalized("bg"), "it", "a language Cohere does not know");
    }

    #[test]
    fn missing_keys_read_as_the_defaults() {
        let options: TranscriptionOptions =
            serde_json::from_value(serde_json::json!({"model": "cohere_nano"})).unwrap();
        assert_eq!(options.model, TranscriptionModel::CohereNano);
        assert_eq!(options.language, "it");
    }
}
