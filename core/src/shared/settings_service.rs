use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::features::recording::domain::{AudioProfile, CaptureMode, MicMode};
use crate::shared::kernel::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptionDefaults {
    pub model_repo_id: String,
    pub model_revision: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub return_timestamps: bool,
    #[serde(default)]
    pub cpu_threads: u16,
    #[serde(default = "default_chunk_len_s")]
    pub chunk_len_s: f32,
    #[serde(default = "default_overlap_s")]
    pub overlap_s: f32,
    #[serde(default)]
    pub parakeet_tdt: ParakeetTdtDefaults,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParakeetTdtDefaults {
    #[serde(default)]
    pub skip_low_level_enabled: bool,
    #[serde(default = "default_skip_low_level_rms_threshold")]
    pub skip_low_level_rms_threshold: f32,
    #[serde(default = "default_skip_low_level_peak_abs_threshold")]
    pub skip_low_level_peak_abs_threshold: f32,
    #[serde(default = "default_drop_punct_only")]
    pub drop_punct_only: bool,
    #[serde(default)]
    pub encoder_backend: crate::features::transcription::domain::ParakeetEncoderBackend,
    #[serde(default)]
    pub precision_override: crate::features::transcription::domain::ParakeetPrecisionOverride,
}

impl Default for ParakeetTdtDefaults {
    fn default() -> Self {
        Self {
            skip_low_level_enabled: false,
            skip_low_level_rms_threshold: default_skip_low_level_rms_threshold(),
            skip_low_level_peak_abs_threshold: default_skip_low_level_peak_abs_threshold(),
            drop_punct_only: default_drop_punct_only(),
            encoder_backend: crate::features::transcription::domain::ParakeetEncoderBackend::Auto,
            precision_override:
                crate::features::transcription::domain::ParakeetPrecisionOverride::Auto,
        }
    }
}

fn default_chunk_len_s() -> f32 {
    30.0
}

fn default_overlap_s() -> f32 {
    3.0
}

fn default_skip_low_level_rms_threshold() -> f32 {
    0.004
}

fn default_skip_low_level_peak_abs_threshold() -> f32 {
    0.02
}

fn default_drop_punct_only() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSettings {
    pub output_dir: Option<String>,
    pub profile: String,
    pub capture_mode: CaptureMode,
    pub mic_mode: MicMode,
    pub render_gain_db: f32,
    pub mic_gain_db: f32,
    pub render_device_id: Option<String>,
    pub transcription_defaults: TranscriptionDefaults,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SettingsFile {
    version: u32,
    output_dir: Option<String>,
    profile: String,
    #[serde(default)]
    capture_mode: CaptureMode,
    #[serde(default)]
    mic_mode: MicMode,
    #[serde(default)]
    render_gain_db: f32,
    #[serde(default)]
    mic_gain_db: f32,
    #[serde(default)]
    render_device_id: Option<String>,
    #[serde(default = "default_transcription_defaults")]
    transcription_defaults: TranscriptionDefaults,
}

#[derive(Debug)]
pub struct SettingsService {
    path: PathBuf,
    inner: Mutex<SettingsFile>,
}

impl SettingsService {
    pub fn load_or_default(config_dir: impl AsRef<Path>) -> AppResult<Self> {
        let config_dir = config_dir.as_ref();
        std::fs::create_dir_all(config_dir)
            .map_err(|e| AppError::io_path("create config dir", config_dir, e))?;

        let path = config_dir.join("config.json");
        let mut inner = match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str::<SettingsFile>(&s).unwrap_or_else(|_| default_file()),
            Err(_) => default_file(),
        };

        let profile = inner
            .profile
            .parse::<AudioProfile>()
            .unwrap_or(AudioProfile::Speech);
        inner.profile = profile.as_str().to_string();

        let service = Self {
            path,
            inner: Mutex::new(inner),
        };
        service.save()?;
        Ok(service)
    }

    pub fn get(&self) -> AppSettings {
        let inner = self.inner.lock().unwrap();
        AppSettings {
            output_dir: inner.output_dir.clone(),
            profile: inner.profile.clone(),
            capture_mode: inner.capture_mode.clone(),
            mic_mode: inner.mic_mode,
            render_gain_db: inner.render_gain_db,
            mic_gain_db: inner.mic_gain_db,
            render_device_id: inner.render_device_id.clone(),
            transcription_defaults: inner.transcription_defaults.clone(),
        }
    }

    pub fn get_gains_db(&self) -> (f32, f32) {
        let inner = self.inner.lock().unwrap();
        (inner.render_gain_db, inner.mic_gain_db)
    }

    pub fn get_output_dir(&self) -> Option<PathBuf> {
        let inner = self.inner.lock().unwrap();
        inner.output_dir.as_ref().map(PathBuf::from)
    }

    pub fn set_profile(&self, profile: AudioProfile) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        inner.profile = profile.as_str().to_string();
        drop(inner);
        self.save()
    }

    pub fn set_output_dir(&self, output_dir: Option<PathBuf>) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        inner.output_dir = output_dir.map(|p| p.display().to_string());
        drop(inner);
        self.save()
    }

    pub fn set_capture_mode(&self, capture_mode: CaptureMode) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        inner.capture_mode = capture_mode;
        drop(inner);
        self.save()
    }

    pub fn set_mic_mode(&self, mic_mode: MicMode) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        inner.mic_mode = mic_mode;
        drop(inner);
        self.save()
    }

    pub fn set_gains_db(&self, render_gain_db: f32, mic_gain_db: f32) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        inner.render_gain_db = normalize_gain_db(render_gain_db);
        inner.mic_gain_db = normalize_gain_db(mic_gain_db);
        drop(inner);
        self.save()
    }

    pub fn set_render_device_id(&self, render_device_id: Option<String>) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        inner.render_device_id = render_device_id.and_then(|s| {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });
        drop(inner);
        self.save()
    }

    pub fn set_transcription_defaults(&self, next: TranscriptionDefaults) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap();
        let chunk_len_s = normalize_chunk_len_s(next.chunk_len_s);
        let mut overlap_s = normalize_overlap_s(next.overlap_s);
        if overlap_s >= chunk_len_s {
            overlap_s = (chunk_len_s - 0.1).max(0.0);
        }
        inner.transcription_defaults = TranscriptionDefaults {
            model_repo_id: next.model_repo_id.trim().to_string(),
            model_revision: next.model_revision.and_then(|s| {
                let t = s.trim().to_string();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            }),
            language: next.language.and_then(|s| {
                let t = s.trim().to_string();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            }),
            return_timestamps: next.return_timestamps,
            cpu_threads: next.cpu_threads,
            chunk_len_s,
            overlap_s,
            parakeet_tdt: next.parakeet_tdt,
        };
        drop(inner);
        self.save()
    }

    pub fn reset_to_defaults(&self) -> AppResult<AppSettings> {
        let mut inner = self.inner.lock().unwrap();
        *inner = default_file();
        drop(inner);
        self.save()?;
        Ok(self.get())
    }

    fn save(&self) -> AppResult<()> {
        let mut inner = self.inner.lock().unwrap().clone();
        if let CaptureMode::App { selected_app } = &mut inner.capture_mode {
            *selected_app = None;
        }

        let json = serde_json::to_string_pretty(&inner)
            .map_err(|e| AppError::infrastructure("serialize settings", e.to_string()))?;
        write_json(&self.path, &json)
    }
}

fn default_file() -> SettingsFile {
    SettingsFile {
        version: 7,
        output_dir: None,
        profile: AudioProfile::Speech.as_str().to_string(),
        capture_mode: CaptureMode::default(),
        mic_mode: MicMode::default(),
        render_gain_db: 0.0,
        mic_gain_db: 0.0,
        render_device_id: None,
        transcription_defaults: default_transcription_defaults(),
    }
}

fn default_transcription_defaults() -> TranscriptionDefaults {
    TranscriptionDefaults {
        model_repo_id: "istupakov/parakeet-tdt-0.6b-v3-onnx".to_string(),
        model_revision: None,
        language: None,
        return_timestamps: false,
        cpu_threads: 0,
        chunk_len_s: default_chunk_len_s(),
        overlap_s: default_overlap_s(),
        parakeet_tdt: ParakeetTdtDefaults::default(),
    }
}

fn write_json(path: &Path, content: &str) -> AppResult<()> {
    std::fs::write(path, content).map_err(|e| AppError::io_path("write settings", path, e))?;
    Ok(())
}

fn normalize_gain_db(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    db.clamp(-60.0, 24.0)
}

fn normalize_chunk_len_s(v: f32) -> f32 {
    if !v.is_finite() {
        return default_chunk_len_s();
    }
    v.clamp(5.0, 120.0)
}

fn normalize_overlap_s(v: f32) -> f32 {
    if !v.is_finite() {
        return default_overlap_s();
    }
    v.clamp(0.0, 30.0)
}
