use std::path::Path;
use std::sync::Arc;

use crate::recording::RecordingPreferences;
use crate::recording::application::ports::PlatformRecordingPorts;
use crate::recording::infrastructure::output_dir::FsRecordingOutput;
use crate::recording::infrastructure::preferences::StoredRecordingPreferences;
use crate::recording::{
    DiagnosticsPorts, DiagnosticsService, RecordingPorts, RecordingService, SystemQueryPorts,
    SystemQueryService,
};
use crate::shared::kernel::error::AppResult;
use crate::shared::preferences::PreferencesStore;
use crate::transcription::TranscriptionPreferences;
use crate::transcription::application::ports::{ModelLocationsPort, ModelStorePort};
use crate::transcription::infrastructure::hardware_detect::HostHardwareProbe;
use crate::transcription::infrastructure::hf_hub_model_store::HfHubModelStore;
use crate::transcription::infrastructure::model_files::FsModelFiles;
use crate::transcription::infrastructure::ort::ort_transcription_engine::OrtTranscriptionEngine;
use crate::transcription::infrastructure::preferences::{
    StoredModelLocations, StoredTranscriptionPreferences,
};
use crate::transcription::infrastructure::run_store::FsRunStore;
use crate::transcription::infrastructure::unsupported::UnsupportedModelStore;
use crate::transcription::infrastructure::wav_source::FormatsWavSourcePort;
use crate::transcription::{TranscriptionPorts, TranscriptionService};

// The only place that chooses among the platforms.
#[cfg(target_os = "macos")]
pub use crate::recording::infrastructure::macos::recording_ports;
#[cfg(all(not(windows), not(target_os = "macos")))]
pub use crate::recording::infrastructure::unsupported::recording_ports;
#[cfg(windows)]
pub use crate::recording::infrastructure::windows::recording_ports;

/// Without a profile folder, runs cannot be kept; without preferences,
/// recording settings are not saved.
pub fn build_app_services(
    config_dir: Option<&Path>,
    preferences: Option<&AppPreferences>,
) -> (
    RecordingService,
    SystemQueryService,
    DiagnosticsService,
    TranscriptionService,
) {
    let PlatformRecordingPorts {
        recorder,
        processes,
        audio_sessions,
        process_loopback,
        render_devices,
        startup_probe,
    } = recording_ports();

    let recording_service = RecordingService::new(
        RecordingPorts {
            recorder,
            processes: Arc::clone(&processes),
            audio_sessions: Arc::clone(&audio_sessions),
            process_loopback,
            output: Arc::new(FsRecordingOutput),
        },
        preferences.map(|p| Arc::clone(&p.recording)),
    );

    let system_query_service = SystemQueryService::new(SystemQueryPorts {
        processes,
        audio_sessions,
        render_devices,
    });

    let diagnostics_service = DiagnosticsService::new(DiagnosticsPorts { startup_probe });
    let model_store: Arc<dyn ModelStorePort> = match HfHubModelStore::from_env() {
        Some(store) => Arc::new(store),
        None => Arc::new(UnsupportedModelStore),
    };
    let transcription_service = TranscriptionService::new(
        TranscriptionPorts {
            engine: Arc::new(OrtTranscriptionEngine::new()),
            model_store,
            model_files: Arc::new(FsModelFiles),
            hardware: Arc::new(HostHardwareProbe),
            wav_source: Arc::new(FormatsWavSourcePort),
            run_store: Arc::new(FsRunStore::new(config_dir.map(Path::to_path_buf))),
        },
        preferences.map(|p| Arc::clone(&p.model_locations)),
    );

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        transcription_service,
    )
}

/// The modules' settings, all kept in one `config.json`.
pub struct AppPreferences {
    pub recording: Arc<RecordingPreferences>,
    pub transcription: Arc<TranscriptionPreferences>,
    /// Where the transcription model was found outside its store.
    pub model_locations: Arc<dyn ModelLocationsPort>,
}

pub fn build_preferences(config_dir: &Path) -> AppResult<AppPreferences> {
    let store = Arc::new(PreferencesStore::open(config_dir)?);
    let recording = RecordingPreferences::load(Arc::new(StoredRecordingPreferences::new(
        Arc::clone(&store),
    )))?;
    let transcription = TranscriptionPreferences::load(Arc::new(
        StoredTranscriptionPreferences::new(Arc::clone(&store)),
    ))?;
    // Written back like the other sections, so that the file shows its key.
    let model_locations = StoredModelLocations::new(store);
    model_locations.save(&model_locations.load())?;
    Ok(AppPreferences {
        recording: Arc::new(recording),
        transcription: Arc::new(transcription),
        model_locations: Arc::new(model_locations),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::*;
    use crate::recording::domain::{AudioProfile, CaptureMode, MicMode};
    use crate::transcription::domain::ParakeetPrecisionOverride;

    fn temp_profile(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-config-{name}-{}-{}",
            std::process::id(),
            crate::shared::kernel::logging::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn saved(dir: &Path) -> Value {
        let text = std::fs::read_to_string(dir.join("config.json")).unwrap();
        assert!(!text.contains("0.0040000"), "f32 widened in {text}");
        serde_json::from_str(&text).unwrap()
    }

    fn default_transcription_json() -> Value {
        json!({
            "model_repo_id": "istupakov/parakeet-tdt-0.6b-v3-onnx",
            "model_revision": null,
            "language": null,
            "return_timestamps": false,
            "cpu_threads": 0,
            "chunk_len_s": 30.0,
            "overlap_s": 3.0,
            "parakeet_tdt": {
                "skip_low_level_enabled": false,
                "skip_low_level_rms_threshold": 0.004,
                "skip_low_level_peak_abs_threshold": 0.02,
                "drop_punct_only": true,
                "encoder_backend": "auto",
                "precision_override": "balanced"
            }
        })
    }

    fn no_model_locations() -> Value {
        json!({"balanced": null, "quality": null})
    }

    #[test]
    fn version_7_config_reads_and_saves_unchanged() {
        let dir = temp_profile("v7");
        let mut transcription = default_transcription_json();
        transcription["language"] = json!("it");
        transcription["return_timestamps"] = json!(true);
        transcription["chunk_len_s"] = json!(45.0);
        transcription["parakeet_tdt"]["encoder_backend"] = json!("cpu_only");
        transcription["parakeet_tdt"]["precision_override"] = json!("auto");
        transcription["parakeet_tdt"]["skip_low_level_enabled"] = json!(true);
        transcription["parakeet_tdt"]["skip_low_level_rms_threshold"] = json!(0.01);
        transcription["parakeet_tdt"]["drop_punct_only"] = json!(false);
        let written = json!({
            "version": 7,
            "output_dir": "D:\\Registrazioni",
            "profile": "studio",
            "capture_mode": {"type": "App", "selected_app": {"type": "ByName", "name": "Teams"}},
            "mic_mode": "auto",
            "render_gain_db": -6.5,
            "mic_gain_db": 3.0,
            "render_device_id": "{0.0.0.00000000}.{device}",
            "transcription_defaults": transcription
        });
        std::fs::write(dir.join("config.json"), written.to_string()).unwrap();

        let AppPreferences {
            recording,
            transcription,
            ..
        } = build_preferences(&dir).unwrap();

        let settings = recording.get();
        assert_eq!(
            settings.output_dir,
            Some(PathBuf::from("D:\\Registrazioni"))
        );
        assert_eq!(settings.profile, AudioProfile::Studio);
        assert!(matches!(
            settings.capture_mode,
            CaptureMode::App {
                selected_app: Some(_)
            }
        ));
        assert_eq!(settings.mic_mode, MicMode::Auto);
        assert_eq!(recording.gains_db(), (-6.5, 3.0));
        assert_eq!(
            settings.render_device_id.as_deref(),
            Some("{0.0.0.00000000}.{device}")
        );
        let defaults = transcription.get();
        assert_eq!(defaults.language.as_deref(), Some("it"));
        assert_eq!(defaults.chunk_len_s, 45.0);
        assert!(defaults.filters.skip_low_level.enabled);
        assert_eq!(defaults.filters.skip_low_level.rms_threshold, 0.01);
        assert!(!defaults.filters.drop_punct_only);

        assert_eq!(
            defaults.parakeet_tdt.precision_override,
            ParakeetPrecisionOverride::Balanced
        );

        // Loading writes the file back: same keys and values, except the
        // selected app, which is never saved, and the retired `auto`
        // precision, which reads as `balanced`; the model locations join.
        let mut expected = written;
        expected["capture_mode"]["selected_app"] = Value::Null;
        expected["transcription_defaults"]["parakeet_tdt"]["precision_override"] =
            json!("balanced");
        expected["transcription_models"] = no_model_locations();
        assert_eq!(saved(&dir), expected);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn first_launch_writes_the_version_7_defaults() {
        let dir = temp_profile("defaults");

        build_preferences(&dir).unwrap();

        assert_eq!(
            saved(&dir),
            json!({
                "version": 7,
                "output_dir": null,
                "profile": "speech",
                "capture_mode": {"type": "SystemMix"},
                "mic_mode": "off",
                "render_gain_db": 0.0,
                "mic_gain_db": 0.0,
                "render_device_id": null,
                "transcription_defaults": default_transcription_json(),
                "transcription_models": no_model_locations()
            })
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reset_restores_both_sections() {
        let dir = temp_profile("reset");
        let AppPreferences {
            recording,
            transcription,
            ..
        } = build_preferences(&dir).unwrap();
        recording.set_profile(AudioProfile::Studio).unwrap();
        recording.set_gains_db(-3.0, 2.0).unwrap();
        let mut defaults = transcription.get();
        defaults.cpu_threads = 8;
        transcription.set(defaults).unwrap();

        recording.reset().unwrap();
        transcription.reset().unwrap();

        let AppPreferences {
            recording,
            transcription,
            ..
        } = build_preferences(&dir).unwrap();
        assert_eq!(recording.get().profile, AudioProfile::Speech);
        assert_eq!(recording.gains_db(), (0.0, 0.0));
        assert_eq!(transcription.get().cpu_threads, 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
