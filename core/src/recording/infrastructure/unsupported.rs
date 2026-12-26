use std::sync::Arc;

use crate::recording::application::ports::PlatformRecordingPorts;
use crate::recording::application::ports::processes::{ProcessAudioSnapshot, ProcessesPort};
use crate::recording::application::ports::recorder::{RecordToWavRequest, RecorderPort};
use crate::recording::application::ports::render_devices::RenderDevicesPort;
use crate::recording::application::ports::startup_probe::StartupProbePort;
use crate::recording::domain::{MicMode, ProcessInfo, RenderDeviceInfo};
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

    fn audio_snapshot(&self, _: Option<&str>) -> AppResult<ProcessAudioSnapshot> {
        Err(AppError::unsupported_platform("audio session inspection"))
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
        _mic_mode: MicMode,
        _render_device_id: Option<&str>,
    ) -> Vec<String> {
        vec!["unsupported platform: recording".to_string()]
    }
}

pub fn recording_ports() -> PlatformRecordingPorts {
    PlatformRecordingPorts {
        recorder: Arc::new(UnsupportedRecorderPort),
        processes: Arc::new(UnsupportedProcessesPort),
        process_loopback: None,
        render_devices: Arc::new(UnsupportedRenderDevicesPort),
        startup_probe: Arc::new(UnsupportedStartupProbePort),
    }
}
