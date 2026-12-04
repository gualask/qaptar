use crate::shared::kernel::error::{AppError, AppResult};

pub type InfraResult<T> = anyhow::Result<T>;

pub fn str_result<T>(res: Result<T, String>) -> InfraResult<T> {
    res.map_err(anyhow::Error::msg)
}

pub fn run<T>(op: &'static str, f: impl FnOnce() -> InfraResult<T>) -> AppResult<T> {
    f().map_err(|e| map_anyhow(op, e))
}

fn map_anyhow(op: &'static str, err: anyhow::Error) -> AppError {
    if let Some(io) = err.downcast_ref::<std::io::Error>() {
        return AppError::io(op, std::io::Error::new(io.kind(), io.to_string()));
    }

    #[cfg(windows)]
    if let Some(w) = err.downcast_ref::<windows::core::Error>() {
        return AppError::windows(op, w.clone());
    }

    AppError::infrastructure(op, format!("{err:#}"))
}
