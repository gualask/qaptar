use std::path::{Path, PathBuf};
use std::sync::OnceLock;

struct CrashLogConfig {
    dirs: Vec<PathBuf>,
}

static CONFIG: OnceLock<CrashLogConfig> = OnceLock::new();

pub fn init_crash_logging(config_dir: PathBuf, output_dir: Option<PathBuf>) {
    let mut dirs = Vec::<PathBuf>::new();
    dirs.push(config_dir);
    if let Some(p) = output_dir {
        dirs.push(p);
    }

    let _ = CONFIG.set(CrashLogConfig { dirs });

    std::panic::set_hook(Box::new(|info| {
        // Never panic in the panic hook.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write_crash_log(info)));
    }));
}

fn write_crash_log(info: &std::panic::PanicHookInfo<'_>) {
    let Some(cfg) = CONFIG.get() else {
        return;
    };

    let now_ms = now_unix_ms();
    let file_name = format!("qaptar-crash-{now_ms}.log");

    let mut payload = String::new();
    if let Some(s) = info.payload().downcast_ref::<&str>() {
        payload = s.to_string();
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        payload = s.clone();
    }

    let location = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "unknown".to_string());

    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("<unnamed>");

    let backtrace = std::backtrace::Backtrace::force_capture();

    let content = format!(
        "qaptar crash report\n\
ts_ms={now_ms}\n\
thread={thread_name}\n\
location={location}\n\
payload={payload}\n\
\n\
backtrace:\n\
{backtrace}\n"
    );

    for dir in &cfg.dirs {
        let path = dir.join(&file_name);
        let _ = try_write_file(&path, &content);
    }
}

fn try_write_file(path: &Path, content: &str) -> Result<(), ()> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, content).map_err(|_| ())?;
    Ok(())
}

fn now_unix_ms() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
