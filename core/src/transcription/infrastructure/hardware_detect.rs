use crate::transcription::domain::{ArchKind, HardwareCapabilities, OsKind};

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

pub struct HostHardwareProbe;

impl crate::transcription::application::ports::HardwareProbePort for HostHardwareProbe {
    fn capabilities(&self) -> crate::transcription::domain::HardwareCapabilities {
        detect()
    }
}
