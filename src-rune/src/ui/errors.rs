//! The Italian text of a failure. Core errors carry English for the logs;
//! what the user reads is written here and in each module's `messages`.

use qaptar_core::shared::kernel::error::AppError;
use rune::{CopyError, FileDialogError, OpenPathError};

/// What the user reads when an operation fails.
pub trait UserText {
    fn user_text(&self) -> String;
}

impl UserText for String {
    fn user_text(&self) -> String {
        self.clone()
    }
}

impl UserText for std::io::Error {
    fn user_text(&self) -> String {
        format!("Operazione sul file non riuscita: {self}.")
    }
}

impl UserText for OpenPathError {
    fn user_text(&self) -> String {
        match self {
            Self::Empty | Self::Invalid => "Percorso non valido.".into(),
            Self::Unsupported => "Questo sistema non può aprire il percorso.".into(),
            Self::Failed(why) => format!("Impossibile aprire il percorso: {why}."),
        }
    }
}

impl UserText for FileDialogError {
    fn user_text(&self) -> String {
        format!("Finestra di scelta non disponibile: {self}.")
    }
}

impl UserText for CopyError {
    fn user_text(&self) -> String {
        match self {
            Self::Superseded => "Copia non eseguita: un'altra copia l'ha sostituita.".into(),
            Self::Failed(why) => format!("Copia non riuscita: {why}."),
            _ => "Copia non riuscita.".into(),
        }
    }
}

/// The text of a core error that no module names: a module's own errors
/// (`AppError::Rule`) get their text from that module's `messages`.
pub fn core_error_text(error: &AppError) -> String {
    match error {
        AppError::Cancelled { .. } => "Operazione annullata.".into(),
        AppError::UnsupportedPlatform { feature } => {
            format!("Funzione non disponibile su questo sistema ({feature}).")
        }
        AppError::InvalidInput { message } => format!("Richiesta non valida: {message}."),
        AppError::NotFound { what } => format!("Non trovato: {what}."),
        AppError::Busy { .. } => "Un'altra operazione è già in corso.".into(),
        AppError::Infrastructure { op, message } => {
            format!("Errore interno ({op}): {message}.")
        }
        AppError::Io { op, source } => format!("Errore di accesso ai file ({op}): {source}."),
        AppError::IoPath { path, source, .. } => {
            format!("Impossibile accedere a {} ({source}).", path.display())
        }
        AppError::Rule(rule) => format!("Operazione non riuscita: {rule}."),
    }
}
