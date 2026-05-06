use serde::Serialize;

use crate::features::transcription::domain::{
    ParakeetEncoderBackend, ParakeetPrecisionOverride, ParakeetResolvedPrecision,
};
use crate::infrastructure::system::hardware_detect::{ArchKind, HardwareCapabilities, OsKind};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParakeetChoiceReason {
    UserOverrideQuality,
    UserOverrideBalanced,
    AppleSiliconCoreml,
    MacIntelCpu,
    WindowsCpu,
    LinuxCpu,
    OtherCpu,
    CpuOnlyForced,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ResolvedParakeetChoice {
    pub precision: ParakeetResolvedPrecision,
    pub reason: ParakeetChoiceReason,
}

pub fn resolve_parakeet_choice(
    backend: ParakeetEncoderBackend,
    precision_override: ParakeetPrecisionOverride,
    caps: &HardwareCapabilities,
) -> ResolvedParakeetChoice {
    if let Some(c) = resolve_from_override(precision_override) {
        return c;
    }
    if matches!(backend, ParakeetEncoderBackend::CpuOnly) {
        return ResolvedParakeetChoice {
            precision: ParakeetResolvedPrecision::Balanced,
            reason: ParakeetChoiceReason::CpuOnlyForced,
        };
    }
    resolve_auto(caps)
}

fn resolve_from_override(o: ParakeetPrecisionOverride) -> Option<ResolvedParakeetChoice> {
    match o {
        ParakeetPrecisionOverride::Auto => None,
        ParakeetPrecisionOverride::Quality => Some(ResolvedParakeetChoice {
            precision: ParakeetResolvedPrecision::Quality,
            reason: ParakeetChoiceReason::UserOverrideQuality,
        }),
        ParakeetPrecisionOverride::Balanced => Some(ResolvedParakeetChoice {
            precision: ParakeetResolvedPrecision::Balanced,
            reason: ParakeetChoiceReason::UserOverrideBalanced,
        }),
    }
}

fn resolve_auto(caps: &HardwareCapabilities) -> ResolvedParakeetChoice {
    if caps.apple_silicon {
        return ResolvedParakeetChoice {
            precision: ParakeetResolvedPrecision::Quality,
            reason: ParakeetChoiceReason::AppleSiliconCoreml,
        };
    }

    let reason = match (caps.os, caps.arch) {
        (OsKind::MacOs, ArchKind::X86_64) => ParakeetChoiceReason::MacIntelCpu,
        (OsKind::Windows, _) => ParakeetChoiceReason::WindowsCpu,
        (OsKind::Linux, _) => ParakeetChoiceReason::LinuxCpu,
        _ => ParakeetChoiceReason::OtherCpu,
    };
    ResolvedParakeetChoice {
        precision: ParakeetResolvedPrecision::Balanced,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(os: OsKind, arch: ArchKind, apple_silicon: bool) -> HardwareCapabilities {
        HardwareCapabilities {
            os,
            arch,
            has_avx2: false,
            has_avx_vnni: false,
            has_avx512_vnni: false,
            apple_silicon,
        }
    }

    #[test]
    fn override_quality_wins_regardless_of_hardware() {
        let c = resolve_parakeet_choice(
            ParakeetEncoderBackend::Auto,
            ParakeetPrecisionOverride::Quality,
            &caps(OsKind::Linux, ArchKind::X86_64, false),
        );
        assert_eq!(c.precision, ParakeetResolvedPrecision::Quality);
        assert_eq!(c.reason, ParakeetChoiceReason::UserOverrideQuality);
    }

    #[test]
    fn override_balanced_wins_regardless_of_hardware() {
        let c = resolve_parakeet_choice(
            ParakeetEncoderBackend::Auto,
            ParakeetPrecisionOverride::Balanced,
            &caps(OsKind::MacOs, ArchKind::Aarch64, true),
        );
        assert_eq!(c.precision, ParakeetResolvedPrecision::Balanced);
        assert_eq!(c.reason, ParakeetChoiceReason::UserOverrideBalanced);
    }

    #[test]
    fn cpu_only_forces_balanced() {
        let c = resolve_parakeet_choice(
            ParakeetEncoderBackend::CpuOnly,
            ParakeetPrecisionOverride::Auto,
            &caps(OsKind::MacOs, ArchKind::Aarch64, true),
        );
        assert_eq!(c.precision, ParakeetResolvedPrecision::Balanced);
        assert_eq!(c.reason, ParakeetChoiceReason::CpuOnlyForced);
    }

    #[test]
    fn auto_apple_silicon_picks_quality() {
        let c = resolve_parakeet_choice(
            ParakeetEncoderBackend::Auto,
            ParakeetPrecisionOverride::Auto,
            &caps(OsKind::MacOs, ArchKind::Aarch64, true),
        );
        assert_eq!(c.precision, ParakeetResolvedPrecision::Quality);
        assert_eq!(c.reason, ParakeetChoiceReason::AppleSiliconCoreml);
    }

    #[test]
    fn auto_mac_intel_picks_balanced() {
        let c = resolve_parakeet_choice(
            ParakeetEncoderBackend::Auto,
            ParakeetPrecisionOverride::Auto,
            &caps(OsKind::MacOs, ArchKind::X86_64, false),
        );
        assert_eq!(c.precision, ParakeetResolvedPrecision::Balanced);
        assert_eq!(c.reason, ParakeetChoiceReason::MacIntelCpu);
    }

    #[test]
    fn auto_windows_picks_balanced() {
        let c = resolve_parakeet_choice(
            ParakeetEncoderBackend::Auto,
            ParakeetPrecisionOverride::Auto,
            &caps(OsKind::Windows, ArchKind::X86_64, false),
        );
        assert_eq!(c.precision, ParakeetResolvedPrecision::Balanced);
        assert_eq!(c.reason, ParakeetChoiceReason::WindowsCpu);
    }
}
