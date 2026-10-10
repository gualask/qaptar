use crate::features::recording::{
    DiagnosticsPorts, DiagnosticsService, RecordingPorts, RecordingService, SystemQueryPorts,
    SystemQueryService, WavToolsPorts, WavToolsService,
};
use crate::features::transcription::{TranscriptionPorts, TranscriptionService};

#[cfg(windows)]
pub fn build_app_services() -> (
    RecordingService,
    SystemQueryService,
    DiagnosticsService,
    WavToolsService,
    TranscriptionService,
) {
    use std::sync::Arc;

    use crate::features::recording::ports::AudioSessionsPort;
    use crate::features::recording::ports::ProcessLoopbackPort;
    use crate::features::recording::ports::ProcessesPort;
    use crate::features::recording::ports::RecorderPort;
    use crate::features::recording::ports::RenderDevicesPort;
    use crate::features::recording::ports::StartupProbePort;
    use crate::features::recording::ports::WavToolsPort;

    let recorder: Arc<dyn RecorderPort> =
        Arc::new(crate::infrastructure::windows::recording::recorder_port::WindowsRecorder);
    let processes: Arc<dyn ProcessesPort> =
        Arc::new(crate::infrastructure::windows::ports::WindowsProcessesPort);
    let audio_sessions: Arc<dyn AudioSessionsPort> =
        Arc::new(crate::infrastructure::windows::ports::WindowsAudioSessionsPort);
    let process_loopback: Arc<dyn ProcessLoopbackPort> =
        Arc::new(crate::infrastructure::windows::ports::WindowsProcessLoopbackPort);
    let render_devices: Arc<dyn RenderDevicesPort> =
        Arc::new(crate::infrastructure::windows::ports::WindowsRenderDevicesPort);
    let startup_probe: Arc<dyn StartupProbePort> =
        Arc::new(crate::infrastructure::windows::ports::WindowsStartupProbePort);
    let wav_tools: Arc<dyn WavToolsPort> =
        Arc::new(crate::infrastructure::formats::ports::FormatsWavToolsPort);

    let recording_service = RecordingService::new(RecordingPorts {
        recorder,
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        process_loopback: Arc::clone(&process_loopback),
    });

    let system_query_service = SystemQueryService::new(SystemQueryPorts {
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        render_devices,
    });

    let diagnostics_service = DiagnosticsService::new(DiagnosticsPorts { startup_probe });
    let wav_tools_service = WavToolsService::new(WavToolsPorts { wav_tools });
    let model_resolver = match crate::infrastructure::transcription::hf_hub_model_resolver::HfHubModelResolver::from_env()
    {
        Ok(v) => Arc::new(v) as Arc<dyn crate::features::transcription::ports::ModelResolverPort>,
        Err(e) => Arc::new(
            crate::infrastructure::dev::unsupported_transcription::UnsupportedModelResolver::new(
                e.to_string(),
            ),
        ),
    };
    let engine = Arc::new(
        crate::infrastructure::transcription::ort_transcription_engine::OrtTranscriptionEngine::new(
        ),
    );
    let transcription_service = TranscriptionService::new(TranscriptionPorts {
        engine,
        model_resolver,
        hardware: Arc::new(crate::infrastructure::system::ports::HostHardwareProbe),
        wav_source: Arc::new(crate::infrastructure::formats::ports::FormatsWavSourcePort),
    });

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    )
}

#[cfg(target_os = "macos")]
pub fn build_app_services() -> (
    RecordingService,
    SystemQueryService,
    DiagnosticsService,
    WavToolsService,
    TranscriptionService,
) {
    use std::sync::Arc;

    use crate::features::recording::ports::AudioSessionsPort;
    use crate::features::recording::ports::ProcessLoopbackPort;
    use crate::features::recording::ports::ProcessesPort;
    use crate::features::recording::ports::RecorderPort;
    use crate::features::recording::ports::RenderDevicesPort;
    use crate::features::recording::ports::StartupProbePort;
    use crate::features::recording::ports::WavToolsPort;

    let recorder: Arc<dyn RecorderPort> =
        Arc::new(crate::infrastructure::macos::recording::recorder_port::MacRecorder);
    let processes: Arc<dyn ProcessesPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedProcessesPort);
    let audio_sessions: Arc<dyn AudioSessionsPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedAudioSessionsPort);
    let process_loopback: Arc<dyn ProcessLoopbackPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedProcessLoopbackPort);
    let render_devices: Arc<dyn RenderDevicesPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedRenderDevicesPort);
    let startup_probe: Arc<dyn StartupProbePort> =
        Arc::new(crate::infrastructure::macos::recording::startup_probe::MacStartupProbePort);
    let wav_tools: Arc<dyn WavToolsPort> =
        Arc::new(crate::infrastructure::formats::ports::FormatsWavToolsPort);

    let recording_service = RecordingService::new(RecordingPorts {
        recorder,
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        process_loopback: Arc::clone(&process_loopback),
    });

    let system_query_service = SystemQueryService::new(SystemQueryPorts {
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        render_devices,
    });

    let diagnostics_service = DiagnosticsService::new(DiagnosticsPorts { startup_probe });
    let wav_tools_service = WavToolsService::new(WavToolsPorts { wav_tools });
    let model_resolver = match crate::infrastructure::transcription::hf_hub_model_resolver::HfHubModelResolver::from_env()
    {
        Ok(v) => Arc::new(v) as Arc<dyn crate::features::transcription::ports::ModelResolverPort>,
        Err(e) => Arc::new(
            crate::infrastructure::dev::unsupported_transcription::UnsupportedModelResolver::new(
                e.to_string(),
            ),
        ),
    };
    let engine = Arc::new(
        crate::infrastructure::transcription::ort_transcription_engine::OrtTranscriptionEngine::new(
        ),
    );
    let transcription_service = TranscriptionService::new(TranscriptionPorts {
        engine,
        model_resolver,
        hardware: Arc::new(crate::infrastructure::system::ports::HostHardwareProbe),
        wav_source: Arc::new(crate::infrastructure::formats::ports::FormatsWavSourcePort),
    });

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    )
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn build_app_services() -> (
    RecordingService,
    SystemQueryService,
    DiagnosticsService,
    WavToolsService,
    TranscriptionService,
) {
    use std::sync::Arc;

    use crate::features::recording::ports::AudioSessionsPort;
    use crate::features::recording::ports::ProcessLoopbackPort;
    use crate::features::recording::ports::ProcessesPort;
    use crate::features::recording::ports::RecorderPort;
    use crate::features::recording::ports::RenderDevicesPort;
    use crate::features::recording::ports::StartupProbePort;
    use crate::features::recording::ports::WavToolsPort;

    let recorder: Arc<dyn RecorderPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedRecorderPort);
    let processes: Arc<dyn ProcessesPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedProcessesPort);
    let audio_sessions: Arc<dyn AudioSessionsPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedAudioSessionsPort);
    let process_loopback: Arc<dyn ProcessLoopbackPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedProcessLoopbackPort);
    let render_devices: Arc<dyn RenderDevicesPort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedRenderDevicesPort);
    let startup_probe: Arc<dyn StartupProbePort> =
        Arc::new(crate::infrastructure::dev::unsupported_ports::UnsupportedStartupProbePort);
    let wav_tools: Arc<dyn WavToolsPort> =
        Arc::new(crate::infrastructure::formats::ports::FormatsWavToolsPort);

    let recording_service = RecordingService::new(RecordingPorts {
        recorder,
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        process_loopback: Arc::clone(&process_loopback),
    });

    let system_query_service = SystemQueryService::new(SystemQueryPorts {
        processes: Arc::clone(&processes),
        audio_sessions: Arc::clone(&audio_sessions),
        render_devices,
    });

    let diagnostics_service = DiagnosticsService::new(DiagnosticsPorts { startup_probe });
    let wav_tools_service = WavToolsService::new(WavToolsPorts { wav_tools });
    let model_resolver = match crate::infrastructure::transcription::hf_hub_model_resolver::HfHubModelResolver::from_env()
    {
        Ok(v) => Arc::new(v) as Arc<dyn crate::features::transcription::ports::ModelResolverPort>,
        Err(e) => Arc::new(
            crate::infrastructure::dev::unsupported_transcription::UnsupportedModelResolver::new(
                e.to_string(),
            ),
        ),
    };
    let engine = Arc::new(
        crate::infrastructure::transcription::ort_transcription_engine::OrtTranscriptionEngine::new(
        ),
    );
    let transcription_service = TranscriptionService::new(TranscriptionPorts {
        engine,
        model_resolver,
        hardware: Arc::new(crate::infrastructure::system::ports::HostHardwareProbe),
        wav_source: Arc::new(crate::infrastructure::formats::ports::FormatsWavSourcePort),
    });

    (
        recording_service,
        system_query_service,
        diagnostics_service,
        wav_tools_service,
        transcription_service,
    )
}
