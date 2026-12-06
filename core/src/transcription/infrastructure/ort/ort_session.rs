use std::sync::Mutex;

use ort::environment::Environment;
use ort::session::builder::{GraphOptimizationLevel, SessionBuilder};
use ort::{ep, session::Session};

use crate::shared::kernel::error::{AppError, AppResult};

/// ONNX Runtime allows one environment per process, and none after it is
/// dropped: every session shares this one, built on first use and kept for
/// the life of the process.
static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);

fn environment() -> AppResult<Environment> {
    let mut environment = ENVIRONMENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(environment) = environment.as_ref() {
        return Ok(environment.clone());
    }
    let built = ort::init()
        .with_name("qaptar")
        .build()
        .map_err(|e| AppError::infrastructure("ort environment", e.to_string()))?;
    *environment = Some(built.clone());
    Ok(built)
}

fn session_builder() -> AppResult<SessionBuilder> {
    Session::builder(&environment()?)
        .map_err(|e| AppError::infrastructure("ort session builder", e.to_string()))
}

fn apply_cpu_thread_limit(
    mut builder: SessionBuilder,
    cpu_threads: u16,
) -> AppResult<SessionBuilder> {
    if cpu_threads > 0 {
        builder = builder
            .with_intra_threads(cpu_threads as usize)
            .map_err(|e| AppError::infrastructure("ort intra threads", e.to_string()))?
            .with_inter_threads(1)
            .map_err(|e| AppError::infrastructure("ort inter threads", e.to_string()))?;
    }
    Ok(builder)
}

pub fn create_default_session_builder() -> AppResult<SessionBuilder> {
    let mut builder = session_builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| AppError::infrastructure("ort optimization", e.to_string()))?
        .with_parallel_execution(true)
        .map_err(|e| AppError::infrastructure("ort parallel execution", e.to_string()))?;

    #[cfg(target_os = "windows")]
    {
        let dml = ep::DirectML::default().with_device_id(0).build();
        let cpu = ep::CPU::default().build();

        builder = match builder.clone().with_execution_providers([dml, cpu]) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("DirectML EP init failed, falling back to CPU: {e}");
                builder
                    .with_execution_providers([ep::CPU::default().build()])
                    .map_err(|e| {
                        AppError::infrastructure("ort execution providers", e.to_string())
                    })?
            }
        };
    }

    #[cfg(not(target_os = "windows"))]
    {
        builder = builder
            .with_execution_providers([ep::CPU::default().build()])
            .map_err(|e| AppError::infrastructure("ort execution providers", e.to_string()))?;
    }

    Ok(builder)
}

pub fn create_default_session_builder_limited(cpu_threads: u16) -> AppResult<SessionBuilder> {
    apply_cpu_thread_limit(create_default_session_builder()?, cpu_threads)
}

pub fn create_cpu_session_builder() -> AppResult<SessionBuilder> {
    session_builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| AppError::infrastructure("ort optimization", e.to_string()))?
        .with_parallel_execution(true)
        .map_err(|e| AppError::infrastructure("ort parallel execution", e.to_string()))?
        .with_execution_providers([ep::CPU::default().build()])
        .map_err(|e| AppError::infrastructure("ort execution providers", e.to_string()))
}

pub fn create_cpu_session_builder_limited(cpu_threads: u16) -> AppResult<SessionBuilder> {
    apply_cpu_thread_limit(create_cpu_session_builder()?, cpu_threads)
}

pub fn load_session(builder: &SessionBuilder, path: &std::path::Path) -> AppResult<Session> {
    builder
        .clone()
        .commit_from_file(path)
        .map_err(|e: ort::Error| AppError::infrastructure("ort load session", e.to_string()))
}
