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
use crate::transcription::infrastructure::hf_hub_model_store::HfHubModelStore;
use crate::transcription::infrastructure::model_files::FsModelFiles;
use crate::transcription::infrastructure::preferences::{
    StoredModelLocations, StoredTranscriptionPreferences,
};
use crate::transcription::infrastructure::run_store::FsRunStore;
use crate::transcription::infrastructure::transcribe_cpp_engine::TranscribeCppEngine;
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
            engine: Arc::new(TranscribeCppEngine::new()),
            model_store,
            model_files: Arc::new(FsModelFiles),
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
    /// Where the transcription models and the speech detector were found
    /// outside their store.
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
    use crate::transcription::domain::TranscriptionModel;

    fn temp_profile(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qaptar-config-{name}-{}-{}",
            std::process::id(),
            crate::shared::kernel::clock::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn saved(dir: &Path) -> Value {
        let text = std::fs::read_to_string(dir.join("config.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn default_transcription_json() -> Value {
        json!({"model": "cohere", "language": "it", "speaker_lines": false})
    }

    fn no_model_locations() -> Value {
        json!({"cohere": null, "cohere_nano": null, "speech_detector": null, "diarizer": null})
    }

    #[test]
    fn a_saved_config_reads_and_saves_unchanged() {
        let dir = temp_profile("saved");
        let mut transcription = default_transcription_json();
        transcription["model"] = json!("cohere_nano");
        transcription["language"] = json!("en");
        let written = json!({
            "version": 7,
            "output_dir": "D:\\Registrazioni",
            "profile": "studio",
            "capture_mode": {"type": "App", "selected_app": {"type": "ByName", "name": "Teams"}},
            "mic_mode": "auto",
            // Not exact as an f32: written back widened, it would differ.
            "render_gain_db": -6.1,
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
        assert_eq!(recording.gains_db(), (-6.1, 3.0));
        assert_eq!(
            settings.render_device_id.as_deref(),
            Some("{0.0.0.00000000}.{device}")
        );
        let defaults = transcription.get();
        assert_eq!(defaults.model, TranscriptionModel::CohereNano);
        assert_eq!(defaults.language, "en");

        // Loading writes the file back: same keys and values, except the
        // selected app, which is never saved; the model locations join.
        let mut expected = written;
        expected["capture_mode"]["selected_app"] = Value::Null;
        expected["transcription_models"] = no_model_locations();
        assert_eq!(saved(&dir), expected);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn first_launch_writes_the_defaults() {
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
        defaults.language = "en".into();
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
        assert_eq!(transcription.get().language, "it");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
