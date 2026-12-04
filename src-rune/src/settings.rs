use std::ops::RangeInclusive;

use qaptar_core::transcription::{
    InvalidDefaults, TranscriptionDefaults,
    application::preferences::{
        CHUNK_LEN_RANGE_S, MAX_CPU_THREADS, OVERLAP_RANGE_S, PEAK_THRESHOLD_RANGE,
        RMS_THRESHOLD_RANGE,
    },
};
use rune::{TextEdit, Tx};

use crate::{state::State, ui::errors::UserText};

pub struct Draft {
    pub transcription: TranscriptionDefaults,
    pub threads: TextEdit,
    pub chunk: TextEdit,
    pub overlap: TextEdit,
    pub rms: TextEdit,
    pub peak: TextEdit,
}

impl Draft {
    fn new(transcription: TranscriptionDefaults) -> Self {
        Self {
            threads: field(transcription.cpu_threads),
            chunk: field(transcription.chunk_len_s),
            overlap: field(transcription.overlap_s),
            rms: field(transcription.parakeet_tdt.skip_low_level_rms_threshold),
            peak: field(transcription.parakeet_tdt.skip_low_level_peak_abs_threshold),
            transcription,
        }
    }

    fn transcription_defaults(&self) -> Result<TranscriptionDefaults, String> {
        let mut defaults = self.transcription.clone();
        defaults.cpu_threads = self
            .threads
            .text
            .trim()
            .parse::<u16>()
            .map_err(|_| invalid_message(InvalidDefaults::CpuThreads))?;
        defaults.chunk_len_s = number(&self.chunk, InvalidDefaults::ChunkLen)?;
        defaults.overlap_s = number(&self.overlap, InvalidDefaults::Overlap)?;
        defaults.parakeet_tdt.skip_low_level_rms_threshold =
            number(&self.rms, InvalidDefaults::RmsThreshold)?;
        defaults.parakeet_tdt.skip_low_level_peak_abs_threshold =
            number(&self.peak, InvalidDefaults::PeakThreshold)?;
        defaults.validate().map_err(invalid_message)?;
        Ok(defaults)
    }
}

pub fn open(state: &mut State, _: &mut Tx) {
    if let Some(settings) = &state.settings {
        let defaults = state
            .session_transcription
            .clone()
            .unwrap_or_else(|| settings.transcription.get());
        state.settings_draft = Some(Draft::new(defaults));
        state.show_settings = true;
        state.show_maintenance = false;
        state.confirmation = None;
        state.message = None;
    }
}

pub fn gains(state: &State) -> [f32; 2] {
    state.pending_gains.unwrap_or_else(|| {
        let (output, mic) = state
            .settings
            .as_ref()
            .map(|settings| settings.recording.gains_db())
            .unwrap_or_default();
        [output, mic]
    })
}

pub fn change_gain(state: &mut State, channel: usize, value: f32, done: bool) {
    if state.settings.is_none() {
        return;
    }
    let mut gains = gains(state);
    gains[channel] = value;
    let [output, mic] = gains;
    let result = state.recorder.set_gains_db(output, mic, done);
    state.pending_gains = (!done).then_some(gains);
    if done {
        state.report(result);
    }
}

pub fn apply_transcription(state: &mut State, save: bool) {
    let (Some(draft), Some(settings)) = (&state.settings_draft, &state.settings) else {
        return;
    };
    let result = draft.transcription_defaults().and_then(|defaults| {
        if save {
            settings
                .transcription
                .set(defaults)
                .map_err(|error| error.user_text())?;
            state.session_transcription = None;
        } else {
            state.session_transcription = Some(defaults);
        }
        Ok(())
    });
    state.message = Some(match result {
        Ok(()) if save => "Preferenze di trascrizione salvate.".into(),
        Ok(()) => "Opzioni applicate alle nuove trascrizioni di questa sessione.".into(),
        Err(error) => error,
    });
}

fn field(value: impl ToString) -> TextEdit {
    TextEdit::new(value.to_string())
}

fn number(edit: &TextEdit, field: InvalidDefaults) -> Result<f32, String> {
    edit.text
        .trim()
        .replace(',', ".")
        .parse::<f32>()
        .map_err(|_| invalid_message(field))
}

fn invalid_message(invalid: InvalidDefaults) -> String {
    let range = |label: &str, range: RangeInclusive<f32>| {
        format!(
            "{label}: inserisci un numero da {} a {}.",
            range.start(),
            range.end()
        )
    };
    match invalid {
        InvalidDefaults::CpuThreads => {
            format!("Thread CPU: inserisci un intero da 0 a {MAX_CPU_THREADS}.")
        }
        InvalidDefaults::ChunkLen => range("Durata blocco", CHUNK_LEN_RANGE_S),
        InvalidDefaults::Overlap => range("Sovrapposizione", OVERLAP_RANGE_S),
        InvalidDefaults::OverlapNotBelowChunk => {
            "La sovrapposizione deve essere inferiore alla durata del blocco.".into()
        }
        InvalidDefaults::RmsThreshold => range("Soglia RMS", RMS_THRESHOLD_RANGE),
        InvalidDefaults::PeakThreshold => range("Soglia di picco", PEAK_THRESHOLD_RANGE),
    }
}
