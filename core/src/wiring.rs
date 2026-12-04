use std::sync::Arc;

use crate::features::recording::ports::{PlatformRecordingPorts, WavToolsPort};
use crate::features::recording::{
    DiagnosticsPorts, DiagnosticsService, RecordingPorts, RecordingService, SystemQueryPorts,
    SystemQueryService, WavToolsPorts, WavToolsService,
};
use crate::features::transcription::ports::ModelResolverPort;
use crate::features::transcription::{TranscriptionPorts, TranscriptionService};
use crate::infrastructure::dev::unsupported_transcription::UnsupportedModelResolver;
use crate::infrastructure::formats::ports::{FormatsWavSourcePort, FormatsWavToolsPort};
use crate::infrastructure::system::ports::HostHardwareProbe;
use crate::infrastructure::transcription::hf_hub_model_resolver::HfHubModelResolver;
use crate::infrastructure::transcription::ort_transcription_engine::OrtTranscriptionEngine;

// The only place that chooses among the platforms.
#[cfg(all(not(windows), not(target_os = "macos")))]
pub use crate::infrastructure::dev::unsupported_ports::recording_ports;
#[cfg(target_os = "macos")]
pub use crate::infrastructure::macos::recording_ports;
#[cfg(windows)]
pub use crate::infrastructure::windows::recording_ports;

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
    });

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    )
}
