import { useCallback } from 'react';
import {
    recordingSetGainsDb,
    settingsGet,
    settingsReset,
    settingsSetCaptureMode,
    settingsSetGainsDb,
    settingsSetMicMode,
    settingsSetOutputDir,
    settingsSetProfile,
    settingsSetRenderDeviceId,
    settingsSetTranscriptionDefaults,
} from '@/shared/api';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import type { AudioProfileId, CaptureMode, MicModeId } from '@/types';

export function useSettingsPersistence(appendUiError: (message: string) => void) {
    const safeInvoke = useSafeInvoke(appendUiError);

    const get = useCallback(() => {
        return safeInvoke('settings_get', settingsGet);
    }, [safeInvoke]);

    const reset = useCallback(() => {
        return safeInvoke('settings_reset', settingsReset);
    }, [safeInvoke]);

    const setProfile = useCallback(
        (next: AudioProfileId) => {
            return safeInvoke('settings_set_profile', () => settingsSetProfile(next));
        },
        [safeInvoke],
    );

    const setMicMode = useCallback(
        (next: MicModeId) => {
            return safeInvoke('settings_set_mic_mode', () => settingsSetMicMode(next));
        },
        [safeInvoke],
    );

    const setCaptureMode = useCallback(
        (next: CaptureMode) => {
            return safeInvoke('settings_set_capture_mode', () => settingsSetCaptureMode(next));
        },
        [safeInvoke],
    );

    const setOutputDir = useCallback(
        (next: string | null) => {
            return safeInvoke('settings_set_output_dir', () => settingsSetOutputDir(next));
        },
        [safeInvoke],
    );

    const setGainsDb = useCallback(
        async (next: { renderGainDb: number; micGainDb: number }) => {
            await safeInvoke('recording_set_gains_db', () =>
                recordingSetGainsDb(next.renderGainDb, next.micGainDb),
            );
            await safeInvoke('settings_set_gains_db', () =>
                settingsSetGainsDb(next.renderGainDb, next.micGainDb),
            );
        },
        [safeInvoke],
    );

    const setRenderDeviceId = useCallback(
        (next: string | null) => {
            return safeInvoke('settings_set_render_device_id', () =>
                settingsSetRenderDeviceId(next),
            );
        },
        [safeInvoke],
    );

    const setTranscriptionDefaults = useCallback(
        (next: {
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
        }) => {
            return safeInvoke('settings_set_transcription_defaults', () =>
                settingsSetTranscriptionDefaults(next),
            );
        },
        [safeInvoke],
    );

    return {
        get,
        reset,
        setProfile,
        setMicMode,
        setCaptureMode,
        setOutputDir,
        setGainsDb,
        setRenderDeviceId,
        setTranscriptionDefaults,
    };
}
