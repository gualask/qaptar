use std::sync::Arc;

use crate::recording::application::ports::{PlatformRecordingPorts, WavToolsPort};
use crate::recording::infrastructure::wav_tools::FormatsWavToolsPort;
use crate::recording::{
    DiagnosticsPorts, DiagnosticsService, RecordingPorts, RecordingService, SystemQueryPorts,
    SystemQueryService, WavToolsPorts, WavToolsService,
};
use crate::transcription::application::ports::ModelResolverPort;
use crate::transcription::infrastructure::hardware_detect::HostHardwareProbe;
use crate::transcription::infrastructure::hf_hub_model_resolver::HfHubModelResolver;
use crate::transcription::infrastructure::ort::ort_transcription_engine::OrtTranscriptionEngine;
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

pub fn build_app_services() -> (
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

    let recording_service = RecordingService::new(RecordingPorts {
        recorder,
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        process_loopback,
    });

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
        run_store: Arc::new(FsRunStore),
    });

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    )
}
