use std::path::PathBuf;

use thiserror::Error;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("cancelled: {message}")]
    Cancelled { message: &'static str },

    #[error("unsupported platform: {feature}")]
    UnsupportedPlatform { feature: &'static str },

    #[error("invalid input: {message}")]
    InvalidInput { message: String },

    #[error("not found: {what}")]
    NotFound { what: String },

    #[error("busy: {what}")]
    Busy { what: &'static str },

    #[error("{op} failed: {message}")]
    Infrastructure { op: &'static str, message: String },

    #[error("{op} failed: {source}")]
    Io {
        op: &'static str,
        #[source]
        source: std::io::Error,
    },

    #[error("{op} failed for {path}: {source}")]
    IoPath {
        op: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// A module's own typed error, for the cases the user is told about by
    /// name; the module's interface finds it with `AppError::rule`.
    #[error(transparent)]
    Rule(Box<dyn std::error::Error + Send + Sync>),

    #[cfg(windows)]
    #[error("{op} failed: {source}")]
    Windows {
        op: &'static str,
        #[source]
        source: windows::core::Error,
    },
}

impl AppError {
    pub fn cancelled(message: &'static str) -> Self {
        Self::Cancelled { message }
    }

    pub fn unsupported_platform(feature: &'static str) -> Self {
        Self::UnsupportedPlatform { feature }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::InvalidInput {
            message: message.into(),
        }
    }

    pub fn not_found(what: impl Into<String>) -> Self {
        Self::NotFound { what: what.into() }
    }

    pub fn busy(what: &'static str) -> Self {
        Self::Busy { what }
    }

    pub fn infrastructure(op: &'static str, message: impl Into<String>) -> Self {
        Self::Infrastructure {
            op,
            message: message.into(),
        }
    }

    pub fn io(op: &'static str, source: std::io::Error) -> Self {
        Self::Io { op, source }
    }

    pub fn io_path(op: &'static str, path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::IoPath {
            op,
            path: path.into(),
            source,
        }
    }

    pub fn from_rule(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Rule(Box::new(error))
    }

    /// The module error this wraps, when it is a `T`.
    pub fn rule<T: std::error::Error + 'static>(&self) -> Option<&T> {
        match self {
            Self::Rule(error) => error.downcast_ref::<T>(),
            _ => None,
        }
    }

    #[cfg(windows)]
    pub fn windows(op: &'static str, source: windows::core::Error) -> Self {
        Self::Windows { op, source }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, thiserror::Error, PartialEq)]
    #[error("first")]
    struct First;

    #[derive(Debug, thiserror::Error)]
    #[error("second")]
    struct Second;

    #[test]
    fn a_rule_error_is_found_by_its_type_only() {
        let error = AppError::from_rule(First);
        assert_eq!(error.rule::<First>(), Some(&First));
        assert!(error.rule::<Second>().is_none());
        assert!(AppError::invalid_input("x").rule::<First>().is_none());
        assert_eq!(error.to_string(), "first");
    }
}
