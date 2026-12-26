//! Follow changes to the chosen app without doing process lookups on the
//! audio callback or blocking the thread that drains the audio rings.
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use super::super::audio_sessions::AppAudio;
use super::super::core_audio_tap::CoreAudioLoopbackStream;
use super::super::processes::Instance;
use crate::recording::application::DEBUG_LOG;
use crate::recording::domain::{AppSelector, CaptureError, MicMode};
use crate::shared::kernel::error::{AppError, AppResult};

const REFRESH: Duration = Duration::from_millis(200);

pub struct AppCapture {
    audio: AppAudio,
    updates: Receiver<Result<Option<AppAudio>, String>>,
}

impl AppCapture {
    pub fn new(pid: u32, selection: &AppSelector, mic: MicMode) -> AppResult<Self> {
        let app = Instance::selected(pid, selection)
            .ok_or_else(|| AppError::from_rule(CaptureError::AppNotRunning))?;
        let auto = mic == MicMode::Auto;
        let audio =
            AppAudio::read(pid, auto).map_err(|e| AppError::infrastructure("read app audio", e))?;
        if !app.alive() {
            return Err(AppError::from_rule(CaptureError::AppNotRunning));
        }
        let (tx, updates) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(REFRESH);
                let update = AppAudio::read(pid, auto).map(|audio| app.alive().then_some(audio));
                let ended = !matches!(update, Ok(Some(_)));
                if tx.send(update).is_err() || ended {
                    break;
                }
            }
        });
        Ok(Self { audio, updates })
    }

    pub fn objects(&self) -> &[u32] {
        &self.audio.objects
    }

    pub fn uses_input(&self) -> bool {
        self.audio.uses_input
    }

    /// False means the selected instance exited. End and finalize its WAV.
    pub fn refresh(&mut self, stream: &CoreAudioLoopbackStream) -> Result<bool, String> {
        let update = match self.updates.try_recv() {
            Ok(value) => value?,
            Err(TryRecvError::Empty) => return Ok(true),
            Err(TryRecvError::Disconnected) => return Err("app audio monitor stopped".into()),
        };
        let Some(audio) = update else {
            DEBUG_LOG.event("info", "per_app", "app_exited", &[]);
            return Ok(false);
        };
        if self.audio.objects != audio.objects {
            stream.set_app_processes(&audio.objects)?;
            DEBUG_LOG.event(
                "debug",
                "per_app",
                "tap_updated",
                &[("objects", &audio.objects.len().to_string())],
            );
        }
        self.audio = audio;
        Ok(true)
    }
}
