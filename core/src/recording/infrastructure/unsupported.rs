use std::sync::Arc;

use crate::recording::application::ports::PlatformRecordingPorts;
use crate::recording::application::ports::audio_sessions::AudioSessionsPort;
use crate::recording::application::ports::process_loopback::ProcessLoopbackPort;
use crate::recording::application::ports::processes::ProcessesPort;
use crate::recording::application::ports::recorder::{RecordToWavRequest, RecorderPort};
use crate::recording::application::ports::render_devices::RenderDevicesPort;
use crate::recording::application::ports::startup_probe::StartupProbePort;
use crate::recording::domain::{CaptureMode, MicMode};
use crate::recording::domain::{ProcessInfo, RenderDeviceInfo};
use crate::shared::kernel::error::{AppError, AppResult};

pub struct UnsupportedRecorderPort;

impl RecorderPort for UnsupportedRecorderPort {
    fn supports_app_capture(&self) -> bool {
        false
    }

    fn supports_output_device_choice(&self) -> bool {
        false
    }

    fn record_to_wav(&self, _req: RecordToWavRequest<'_>) -> AppResult<()> {
        Err(AppError::unsupported_platform("recording"))
    }
}

pub struct UnsupportedProcessesPort;

impl ProcessesPort for UnsupportedProcessesPort {
    fn list_processes(&self) -> AppResult<Vec<ProcessInfo>> {
        Err(AppError::unsupported_platform("process listing"))
    }
}

pub struct UnsupportedAudioSessionsPort;

impl AudioSessionsPort for UnsupportedAudioSessionsPort {
    fn list_active_audio_session_pids(
        &self,
        _render_device_id: Option<&str>,
    ) -> AppResult<Vec<u32>> {
        Err(AppError::unsupported_platform("audio session inspection"))
    }

    fn best_session_peak_pid(
        &self,
        _render_device_id: Option<&str>,
        _candidate_pids: &[u32],
    ) -> AppResult<Option<(u32, f32)>> {
        Err(AppError::unsupported_platform("audio session inspection"))
    }
}

pub struct UnsupportedProcessLoopbackPort;

impl ProcessLoopbackPort for UnsupportedProcessLoopbackPort {
    fn probe_activation(&self, _pid: u32, _timeout: std::time::Duration) -> AppResult<()> {
        Err(AppError::unsupported_platform(
            "process loopback activation",
        ))
    }
}

pub struct UnsupportedRenderDevicesPort;

impl RenderDevicesPort for UnsupportedRenderDevicesPort {
    fn list_render_devices(&self) -> AppResult<Vec<RenderDeviceInfo>> {
        Err(AppError::unsupported_platform("render devices enumeration"))
    }
}

pub struct UnsupportedStartupProbePort;

impl StartupProbePort for UnsupportedStartupProbePort {
    fn probe_startup_formats(
        &self,
        _mode: &CaptureMode,
        _mic_mode_effective: MicMode,
        _render_device_id: Option<&str>,
    ) -> Vec<String> {
        vec!["unsupported platform: recording".to_string()]
    }
}

pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(UnsupportedRecorderPort),
        processes: Arc::new(UnsupportedProcessesPort),
        audio_sessions: Arc::new(UnsupportedAudioSessionsPort),
        process_loopback: Arc::new(UnsupportedProcessLoopbackPort),
        render_devices: Arc::new(UnsupportedRenderDevicesPort),
        startup_probe: Arc::new(UnsupportedStartupProbePort),
    }
}
