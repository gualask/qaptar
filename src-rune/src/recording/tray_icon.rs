use qaptar_core::recording::RecordingState;
use rune::TrayIcon;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RecordingIcon {
    Idle,
    Active,
    Error,
}

impl From<&RecordingState> for RecordingIcon {
    fn from(state: &RecordingState) -> Self {
        match state {
            RecordingState::Idle => Self::Idle,
            RecordingState::Preparing
            | RecordingState::Starting
            | RecordingState::Recording { .. }
            | RecordingState::Stopping => Self::Active,
            RecordingState::Error { .. } => Self::Error,
        }
    }
}

/// The tray tooltip for the recording state.
pub fn tooltip(state: &RecordingState) -> &'static str {
    match state {
        RecordingState::Idle => "Qaptar · Pronto",
        RecordingState::Preparing | RecordingState::Starting => "Qaptar · Avvio registrazione",
        RecordingState::Recording { .. } => "Qaptar · Registrazione in corso",
        RecordingState::Stopping => "Qaptar · Salvataggio WAV",
        RecordingState::Error { .. } => "Qaptar · Errore di registrazione",
    }
}

impl RecordingIcon {
    pub fn image(self) -> TrayIcon {
        const SIZE: usize = 20;
        const INK: [u8; 4] = [255; 4];
        const CLEAR: [u8; 4] = [0; 4];
        let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let pixel = match self {
                    Self::Idle => {
                        let bars = [(2, 6), (6, 12), (10, 16), (14, 10), (18, 4)];
                        if bars.iter().any(|&(left, height)| {
                            (left..left + 2).contains(&x)
                                && ((SIZE - height) / 2..(SIZE + height) / 2).contains(&y)
                        }) {
                            INK
                        } else {
                            CLEAR
                        }
                    }
                    Self::Active => {
                        let center = (SIZE as f32 - 1.) / 2.;
                        let distance = (x as f32 - center).hypot(y as f32 - center);
                        let alpha = ((7. - distance).clamp(0., 1.) * 255.).round() as u8;
                        [255, 64, 75, alpha]
                    }
                    Self::Error => {
                        let inside =
                            (2..=17).contains(&y) && x.abs_diff(9).max(x.abs_diff(10)) <= y / 2 + 1;
                        let mark = (9..=10).contains(&x) && ((7..=11).contains(&y) || y == 14);
                        if inside && !mark { INK } else { CLEAR }
                    }
                };
                pixels.extend_from_slice(&pixel);
            }
        }
        TrayIcon::rgba(SIZE as u32, SIZE as u32, pixels).template(self != Self::Active)
    }
}
