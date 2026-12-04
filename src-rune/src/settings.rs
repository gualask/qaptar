use qaptar_core::{
    recording::RecordingPreferences,
    transcription::{TranscriptionDefaults, TranscriptionPreferences},
};
use rune::{TextEdit, Tx};

use crate::state::State;

/// The saved settings of both modules, from `config.json`.
pub struct Preferences {
    pub recording: RecordingPreferences,
    pub transcription: TranscriptionPreferences,
}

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
            .ok()
            .filter(|value| *value <= 64)
            .ok_or("Thread CPU: inserisci un intero da 0 a 64.")?;
        defaults.chunk_len_s = number(&self.chunk, "Durata blocco", 5., 120.)?;
        defaults.overlap_s = number(&self.overlap, "Sovrapposizione", 0., 30.)?;
        if defaults.overlap_s >= defaults.chunk_len_s {
            return Err("La sovrapposizione deve essere inferiore alla durata del blocco.".into());
        }
        defaults.parakeet_tdt.skip_low_level_rms_threshold =
            number(&self.rms, "Soglia RMS", 0., 0.2)?;
        defaults.parakeet_tdt.skip_low_level_peak_abs_threshold =
            number(&self.peak, "Soglia di picco", 0., 1.)?;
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
    let Some(settings) = &state.settings else {
        return;
    };
    let mut gains = gains(state);
    gains[channel] = value;
    let [output, mic] = gains;
    state.recorder.set_gains_db(output, mic);
    state.pending_gains = (!done).then_some(gains);
    if done {
        let result = settings.recording.set_gains_db(output, mic);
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
                .map_err(|error| error.to_string())?;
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

fn number(edit: &TextEdit, label: &str, min: f32, max: f32) -> Result<f32, String> {
    edit.text
        .trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|value| (min..=max).contains(value))
        .ok_or_else(|| format!("{label}: inserisci un numero da {min} a {max}."))
}
