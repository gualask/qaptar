type HardwareOsKind = 'mac_os' | 'windows' | 'linux' | 'other';
type HardwareArchKind = 'aarch64' | 'x86_64' | 'other';

export type HardwareCapabilities = {
    os: HardwareOsKind;
    arch: HardwareArchKind;
    has_avx2: boolean;
    has_avx_vnni: boolean;
    has_avx512_vnni: boolean;
    apple_silicon: boolean;
};
