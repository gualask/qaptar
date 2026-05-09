import { bridge } from '@/infra/bridge';

import type { AppSettings, AudioProfileId, CaptureMode, MicModeId } from '@/types';

export function settingsGet() {
    return bridge.invoke<AppSettings>('settings_get');
}

export function settingsReset() {
    return bridge.invoke<AppSettings>('settings_reset');
}

export function settingsSetProfile(profile: AudioProfileId) {
    return bridge.invoke('settings_set_profile', { profile });
}

export function settingsSetMicMode(micMode: MicModeId) {
    return bridge.invoke('settings_set_mic_mode', { micMode });
}

export function settingsSetOutputDir(outputDir: string | null) {
    return bridge.invoke('settings_set_output_dir', { outputDir });
}

export function settingsSetCaptureMode(mode: CaptureMode) {
    return bridge.invoke('settings_set_capture_mode', { mode });
}

export function settingsSetGainsDb(renderGainDb: number, micGainDb: number) {
    return bridge.invoke('settings_set_gains_db', { renderGainDb, micGainDb });
}

export function settingsSetRenderDeviceId(renderDeviceId: string | null) {
    return bridge.invoke('settings_set_render_device_id', { renderDeviceId });
}

export function settingsSetTranscriptionDefaults(args: {
    model_repo_id: string;
    model_revision: string | null;
    language: string | null;
    return_timestamps: boolean;
    cpu_threads: number;
    chunk_len_s: number;
    overlap_s: number;
    parakeet_tdt: {
        skip_low_level_enabled: boolean;
        skip_low_level_rms_threshold: number;
        skip_low_level_peak_abs_threshold: number;
        drop_punct_only: boolean;
        encoder_backend: 'auto' | 'cpu_only';
        precision_override: 'auto' | 'quality' | 'balanced';
    };
}) {
    return bridge.invoke('settings_set_transcription_defaults', { args });
}
