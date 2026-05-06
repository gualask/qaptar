use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OsKind {
    MacOs,
    Windows,
    Linux,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArchKind {
    Aarch64,
    X86_64,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct HardwareCapabilities {
    pub os: OsKind,
    pub arch: ArchKind,
    pub has_avx2: bool,
    pub has_avx_vnni: bool,
    pub has_avx512_vnni: bool,
    pub apple_silicon: bool,
}

pub fn detect() -> HardwareCapabilities {
    let os = if cfg!(target_os = "macos") {
        OsKind::MacOs
    } else if cfg!(target_os = "windows") {
        OsKind::Windows
    } else if cfg!(target_os = "linux") {
        OsKind::Linux
    } else {
        OsKind::Other
    };

    let arch = if cfg!(target_arch = "aarch64") {
        ArchKind::Aarch64
    } else if cfg!(target_arch = "x86_64") {
        ArchKind::X86_64
    } else {
        ArchKind::Other
    };

    let (has_avx2, has_avx_vnni, has_avx512_vnni) = detect_x86_features();
    let apple_silicon = matches!(os, OsKind::MacOs) && matches!(arch, ArchKind::Aarch64);

    HardwareCapabilities {
        os,
        arch,
        has_avx2,
        has_avx_vnni,
        has_avx512_vnni,
        apple_silicon,
    }
}

#[cfg(target_arch = "x86_64")]
fn detect_x86_features() -> (bool, bool, bool) {
    let avx2 = std::is_x86_feature_detected!("avx2");
    let avx_vnni = std::is_x86_feature_detected!("avxvnni");
    let avx512_vnni = std::is_x86_feature_detected!("avx512vnni");
    (avx2, avx_vnni, avx512_vnni)
}

#[cfg(not(target_arch = "x86_64"))]
fn detect_x86_features() -> (bool, bool, bool) {
    (false, false, false)
}
