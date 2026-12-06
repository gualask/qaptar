use std::ops::RangeInclusive;

use qaptar_core::transcription::{
    InvalidDefaults, TranscriptionDefaults,
    application::preferences::{
        CHUNK_LEN_RANGE_S, MAX_CPU_THREADS, OVERLAP_RANGE_S, PEAK_THRESHOLD_RANGE,
        RMS_THRESHOLD_RANGE,
    },
};
use rune::{TextEdit, Tx};

use super::TranscriptionHost;
use crate::ui::errors::UserText;

pub struct Draft {
    pub transcription: TranscriptionDefaults,
    pub threads: TextEdit,
    pub chunk: TextEdit,
    pub overlap: TextEdit,
    pub rms: TextEdit,
    pub peak: TextEdit,
    /// The key of the open menu, while the settings are open.
    pub open_menu: Option<&'static str>,
}

impl Draft {
    fn new(transcription: TranscriptionDefaults) -> Self {
        Self {
            threads: field(transcription.cpu_threads),
            chunk: field(transcription.chunk_len_s),
            overlap: field(transcription.overlap_s),
            rms: field(transcription.filters.skip_low_level.rms_threshold),
            peak: field(transcription.filters.skip_low_level.peak_abs_threshold),
            open_menu: None,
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
        defaults.filters.skip_low_level.rms_threshold =
            number(&self.rms, InvalidDefaults::RmsThreshold)?;
        defaults.filters.skip_low_level.peak_abs_threshold =
            number(&self.peak, InvalidDefaults::PeakThreshold)?;
        defaults.validate().map_err(invalid_message)?;
        Ok(defaults)
    }
}

pub fn open<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    let screen = state.transcription_mut();
    if screen.preferences.is_none() {
        return;
    }
    if let Some(defaults) = screen.defaults() {
        screen.draft = Some(Draft::new(defaults));
        screen.refresh_models();
        *state.confirmation_mut() = None;
        *state.message_mut() = None;
    }
}

/// Leaves the settings without applying the draft.
pub fn close<S: TranscriptionHost>(state: &mut S, _: &mut Tx) {
    state.transcription_mut().draft = None;
}

/// Applies the draft to this session's new runs, or saves it.
pub fn apply<S: TranscriptionHost>(state: &mut S, save: bool) {
    let screen = state.transcription_mut();
    let (Some(draft), Some(preferences)) = (&screen.draft, screen.preferences.clone()) else {
        return;
    };
    let result = draft.transcription_defaults().and_then(|defaults| {
        if save {
            preferences
                .set(defaults)
                .map_err(|error| error.user_text())?;
            screen.session_defaults = None;
        } else {
            screen.session_defaults = Some(defaults);
        }
        Ok(())
    });
    state.say(match result {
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
        InvalidDefaults::Language => "Lingua: scegline una dall'elenco.".into(),
    }
}
