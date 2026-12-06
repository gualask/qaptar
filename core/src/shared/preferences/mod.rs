//! `config.json`: one document, written by sections that each module owns.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::shared::kernel::error::{AppError, AppResult};

/// The `version` key the file carries; existing installs have 7.
pub const CONFIG_VERSION: u32 = 7;

/// The top-level keys of `config.json` that one module owns, as the fields of
/// a struct. A section that is missing or does not parse reads as its default.
pub trait PreferenceSection: Serialize + DeserializeOwned + Default {}

#[derive(Debug)]
pub struct PreferencesStore {
    path: PathBuf,
    document: Mutex<Map<String, Value>>,
}

impl PreferencesStore {
    pub fn open(config_dir: &Path) -> AppResult<Self> {
        std::fs::create_dir_all(config_dir)
            .map_err(|e| AppError::io_path("create config dir", config_dir, e))?;
        let path = config_dir.join("config.json");
        let document = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
            .unwrap_or_default();
        Ok(Self {
            path,
            document: Mutex::new(document),
        })
    }

    pub fn read<S: PreferenceSection>(&self) -> S {
        let document = self.document.lock().unwrap().clone();
        S::deserialize(Value::Object(document)).unwrap_or_default()
    }

    pub fn write<S: PreferenceSection>(&self, section: &S) -> AppResult<()> {
        // Through text, not `to_value`: an `f32` such as 0.004 must stay 0.004
        // in the file instead of widening to 0.004000000189989805.
        let text = serde_json::to_string(section)
            .map_err(|e| AppError::infrastructure("serialize settings", e.to_string()))?;
        let Ok(Value::Object(keys)) = serde_json::from_str::<Value>(&text) else {
            return Err(AppError::infrastructure(
                "serialize settings",
                "a preference section must serialize to an object",
            ));
        };
        let mut document = self.document.lock().unwrap();
        document.extend(keys);
        document.insert("version".into(), Value::from(CONFIG_VERSION));
        let json = serde_json::to_string_pretty(&*document)
            .map_err(|e| AppError::infrastructure("serialize settings", e.to_string()))?;
        crate::shared::fs::write_atomic(&self.path, json.as_bytes())
            .map_err(|e| AppError::io_path("write settings", &self.path, e))
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct First {
        alpha: u32,
    }
    impl PreferenceSection for First {}

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Second {
        beta: String,
    }
    impl PreferenceSection for Second {}

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-preferences-{name}-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sections_keep_each_other_and_unparsable_ones_read_as_default() {
        let dir = temp_dir("sections");
        std::fs::write(
            dir.join("config.json"),
            r#"{"version": 7, "alpha": "not a number", "beta": "kept"}"#,
        )
        .unwrap();
        let store = PreferencesStore::open(&dir).unwrap();

        assert_eq!(store.read::<First>(), First::default());
        assert_eq!(store.read::<Second>().beta, "kept");

        store.write(&First { alpha: 3 }).unwrap();
        let reopened = PreferencesStore::open(&dir).unwrap();
        assert_eq!(reopened.read::<First>(), First { alpha: 3 });
        assert_eq!(reopened.read::<Second>().beta, "kept");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn invalid_file_reads_as_defaults() {
        let dir = temp_dir("invalid");
        std::fs::write(dir.join("config.json"), "{ not json").unwrap();
        let store = PreferencesStore::open(&dir).unwrap();
        assert_eq!(store.read::<First>(), First::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
