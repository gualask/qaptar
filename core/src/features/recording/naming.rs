use std::path::{Path, PathBuf};

use crate::features::recording::domain::CaptureMode;

pub(crate) fn next_available_recording_path(out_dir: &Path, label: &str, ts: &str) -> PathBuf {
    let mut path = out_dir.join(format!("qaptar-{label}-{ts}.wav"));
    if !path.exists() {
        return path;
    }

    for n in 2u32..=999u32 {
        path = out_dir.join(format!("qaptar-{label}-{ts}-{n}.wav"));
        if !path.exists() {
            return path;
        }
    }

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    out_dir.join(format!("qaptar-{label}-{ts}-{nanos}.wav"))
}

pub(crate) fn target_label(mode: &CaptureMode) -> String {
    match mode {
        CaptureMode::SystemMix => "system".to_string(),
        CaptureMode::App { selected_app } => selected_app
            .as_ref()
            .map(|s| match s {
                crate::features::recording::domain::AppSelector::ByExePath { exe_path } => {
                    exe_basename(exe_path).unwrap_or(exe_path)
                }
                crate::features::recording::domain::AppSelector::ByName { name } => name.as_str(),
            })
            .map(strip_exe_suffix)
            .map(sanitize_label)
            .unwrap_or_else(|| "app".to_string()),
    }
}

pub(crate) fn is_valid_filestamp(value: &str) -> bool {
    // Expected format: YYYYMMDD-HHMMSS (15 chars)
    if value.len() != 15 {
        return false;
    }
    let bytes = value.as_bytes();
    if bytes[8] != b'-' {
        return false;
    }
    for (idx, ch) in bytes.iter().copied().enumerate() {
        if idx == 8 {
            continue;
        }
        if !ch.is_ascii_digit() {
            return false;
        }
    }
    true
}

pub(crate) fn timestamp_yyyymmdd_hhmmss() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let (year, month, day, hour, minute, second) = utc_ymdhms_from_unix_seconds(secs);
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

fn exe_basename(path: &str) -> Option<&str> {
    let base = path.rsplit(['/', '\\']).next()?;
    if base.is_empty() {
        return None;
    }
    Some(base)
}

fn strip_exe_suffix(value: &str) -> &str {
    let lower = value.to_ascii_lowercase();
    if lower.ends_with(".exe") && value.len() > 4 {
        &value[..value.len() - 4]
    } else {
        value
    }
}

fn sanitize_label(value: &str) -> String {
    const MAX_CHARS: usize = 32;
    let mut out = String::new();
    for ch in value.chars() {
        let invalid =
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control();
        out.push(if invalid { '_' } else { ch });
    }

    let trimmed = out.trim_matches(|c: char| c == ' ' || c == '.');
    let trimmed = if trimmed.is_empty() {
        "unknown"
    } else {
        trimmed
    };
    let mut limited = trimmed.chars().take(MAX_CHARS).collect::<String>();

    let lower = limited.to_ascii_lowercase();
    let reserved = matches!(
        lower.as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    );
    if reserved {
        limited.insert(0, '_');
    }

    limited
}

fn utc_ymdhms_from_unix_seconds(secs: i64) -> (i32, u8, u8, u8, u8, u8) {
    // Clamp negative times to UNIX_EPOCH for filename stability.
    let secs = secs.max(0);
    let days = secs / 86_400;
    let sec_of_day = secs % 86_400;

    let (year, month, day) = civil_from_days(days);

    let hour = (sec_of_day / 3600) as u8;
    let minute = ((sec_of_day % 3600) / 60) as u8;
    let second = (sec_of_day % 60) as u8;

    (year, month, day, hour, minute, second)
}

fn civil_from_days(days_since_unix_epoch: i64) -> (i32, u8, u8) {
    // Howard Hinnant's algorithm:
    // Converts days since 1970-01-01 to a civil (year, month, day) in the proleptic Gregorian calendar.
    // Ref: https://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let mut y = (yoe as i32) + (era as i32) * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]
    if m <= 2 {
        y += 1;
    }
    (y, m as u8, d)
}
