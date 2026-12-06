use std::path::Path;
use std::sync::Arc;

use crate::recording::RecordingPreferences;
use crate::recording::application::ports::{PlatformRecordingPorts, WavToolsPort};
use crate::recording::infrastructure::output_dir::FsRecordingOutput;
use crate::recording::infrastructure::preferences::StoredRecordingPreferences;
use crate::recording::infrastructure::wav_tools::FormatsWavToolsPort;
use crate::recording::{
    DiagnosticsPorts, DiagnosticsService, RecordingPorts, RecordingService, SystemQueryPorts,
    SystemQueryService, WavToolsPorts, WavToolsService,
};
use crate::shared::kernel::error::AppResult;
use crate::shared::preferences::PreferencesStore;
use crate::transcription::TranscriptionPreferences;
use crate::transcription::application::ports::ModelResolverPort;
use crate::transcription::infrastructure::hardware_detect::HostHardwareProbe;
use crate::transcription::infrastructure::hf_hub_model_resolver::HfHubModelResolver;
use crate::transcription::infrastructure::ort::ort_transcription_engine::OrtTranscriptionEngine;
use crate::transcription::infrastructure::preferences::StoredTranscriptionPreferences;
use crate::transcription::infrastructure::run_store::FsRunStore;
use crate::transcription::infrastructure::unsupported::UnsupportedModelResolver;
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
    WavToolsService,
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
    let wav_tools: Arc<dyn WavToolsPort> = Arc::new(FormatsWavToolsPort);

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
    let wav_tools_service = WavToolsService::new(WavToolsPorts { wav_tools });
    let model_resolver: Arc<dyn ModelResolverPort> = match HfHubModelResolver::from_env() {
        Ok(resolver) => Arc::new(resolver),
        Err(e) => Arc::new(UnsupportedModelResolver::new(e.to_string())),
    };
    let transcription_service = TranscriptionService::new(TranscriptionPorts {
        engine: Arc::new(OrtTranscriptionEngine::new()),
        model_resolver,
        hardware: Arc::new(HostHardwareProbe),
        wav_source: Arc::new(FormatsWavSourcePort),
        run_store: Arc::new(FsRunStore::new(config_dir.map(Path::to_path_buf))),
    });

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    )
}

/// The modules' settings, all kept in one `config.json`.
pub struct AppPreferences {
    pub recording: Arc<RecordingPreferences>,
    pub transcription: Arc<TranscriptionPreferences>,
}

pub fn build_preferences(config_dir: &Path) -> AppResult<AppPreferences> {
    let store = Arc::new(PreferencesStore::open(config_dir)?);
    let recording = RecordingPreferences::load(Arc::new(StoredRecordingPreferences::new(
        Arc::clone(&store),
    )))?;
    let transcription =
        TranscriptionPreferences::load(Arc::new(StoredTranscriptionPreferences::new(store)))?;
    Ok(AppPreferences {
        recording: Arc::new(recording),
        transcription: Arc::new(transcription),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::*;
    use crate::recording::domain::{AudioProfile, CaptureMode, MicMode};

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
                "precision_override": "auto"
            }
        })
    }

    #[test]
    fn version_7_config_reads_and_saves_unchanged() {
        let dir = temp_profile("v7");
        let mut transcription = default_transcription_json();
        transcription["language"] = json!("it");
        transcription["return_timestamps"] = json!(true);
        transcription["chunk_len_s"] = json!(45.0);
        transcription["parakeet_tdt"]["encoder_backend"] = json!("cpu_only");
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

        // Loading writes the file back: same keys and values, except the
        // selected app, which is never saved.
        let mut expected = written;
        expected["capture_mode"]["selected_app"] = Value::Null;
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
                "transcription_defaults": default_transcription_json()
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
        } = build_preferences(&dir).unwrap();
        assert_eq!(recording.get().profile, AudioProfile::Speech);
        assert_eq!(recording.gains_db(), (0.0, 0.0));
        assert_eq!(transcription.get().cpu_threads, 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
