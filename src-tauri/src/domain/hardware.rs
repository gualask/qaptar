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
