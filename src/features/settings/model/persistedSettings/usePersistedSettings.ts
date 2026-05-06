import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { useCallback, useEffect, useState } from 'react';

import type { AppSettings, AudioProfileId, CaptureMode, MicModeId } from '@/types';
import { isAudioProfileId, isMicModeId } from '@/types';
import { useSettingsPersistence } from './useSettingsPersistence';

export function usePersistedSettings(appendUiError: (message: string) => void) {
    const persistence = useSettingsPersistence(appendUiError);
    const {
        get,
        reset: persistReset,
        setProfile: persistProfile,
        setMicMode: persistMicMode,
        setCaptureMode: persistCaptureMode,
        setOutputDir: persistOutputDir,
        setGainsDb: persistGainsDb,
        setRenderDeviceId: persistRenderDeviceId,
        setTranscriptionDefaults: persistTranscriptionDefaults,
    } = persistence;

    const [profile, setProfile] = useState<AudioProfileId>('speech');
    const [micMode, setMicMode] = useState<MicModeId>('off');
    const [outputDir, setOutputDir] = useState<string>('');
    const [captureMode, setCaptureMode] = useState<CaptureMode>({ type: 'SystemMix' });
    const [renderGainDb, setRenderGainDb] = useState<number>(0);
    const [micGainDb, setMicGainDb] = useState<number>(0);
    const [renderDeviceId, setRenderDeviceId] = useState<string | null>(null);
    const [transcriptionModelRepoId, setTranscriptionModelRepoId] = useState<string>(
        'istupakov/parakeet-tdt-0.6b-v3-onnx',
    );
    const [transcriptionModelRevision, setTranscriptionModelRevision] = useState<string>('');
    const [transcriptionLanguage, setTranscriptionLanguage] = useState<string>('');
    const [transcriptionReturnTimestamps, setTranscriptionReturnTimestamps] =
        useState<boolean>(false);
    const [transcriptionCpuThreads, setTranscriptionCpuThreads] = useState<number>(0);
    const [transcriptionChunkLenS, setTranscriptionChunkLenS] = useState<number>(30);
    const [transcriptionOverlapS, setTranscriptionOverlapS] = useState<number>(3);
    const [parakeetSkipLowLevelEnabled, setParakeetSkipLowLevelEnabled] = useState<boolean>(false);
    const [parakeetSkipLowLevelRmsThreshold, setParakeetSkipLowLevelRmsThreshold] =
        useState<number>(0.004);
    const [parakeetSkipLowLevelPeakAbsThreshold, setParakeetSkipLowLevelPeakAbsThreshold] =
        useState<number>(0.02);
    const [parakeetDropPunctOnly, setParakeetDropPunctOnly] = useState<boolean>(true);
    const [parakeetEncoderBackend, setParakeetEncoderBackend] = useState<'auto' | 'cpu_only'>(
        'auto',
    );
    const [parakeetPrecisionOverride, setParakeetPrecisionOverride] = useState<
        'auto' | 'quality' | 'balanced'
    >('auto');

    const applySettings = useCallback((settings: AppSettings) => {
        if (isAudioProfileId(settings.profile)) {
            setProfile(settings.profile);
        }
        if (isMicModeId(settings.mic_mode)) {
            setMicMode(settings.mic_mode);
        }
        setOutputDir(settings.output_dir ?? '');
        setCaptureMode(settings.capture_mode ?? { type: 'SystemMix' });
        setRenderGainDb(typeof settings.render_gain_db === 'number' ? settings.render_gain_db : 0);
        setMicGainDb(typeof settings.mic_gain_db === 'number' ? settings.mic_gain_db : 0);
        setRenderDeviceId(
            typeof settings.render_device_id === 'string' ? settings.render_device_id : null,
        );

        const td = settings.transcription_defaults;
        if (td && typeof td.model_repo_id === 'string' && td.model_repo_id.trim()) {
            setTranscriptionModelRepoId(td.model_repo_id);
        }
        setTranscriptionModelRevision(
            typeof td?.model_revision === 'string' ? td.model_revision : '',
        );
        setTranscriptionLanguage(typeof td?.language === 'string' ? td.language : '');
        setTranscriptionReturnTimestamps(!!td?.return_timestamps);
        setTranscriptionCpuThreads(typeof td?.cpu_threads === 'number' ? td.cpu_threads : 0);
        setTranscriptionChunkLenS(typeof td?.chunk_len_s === 'number' ? td.chunk_len_s : 30);
        setTranscriptionOverlapS(typeof td?.overlap_s === 'number' ? td.overlap_s : 3);
        const p = td?.parakeet_tdt;
        setParakeetSkipLowLevelEnabled(!!p?.skip_low_level_enabled);
        setParakeetSkipLowLevelRmsThreshold(
            typeof p?.skip_low_level_rms_threshold === 'number'
                ? p.skip_low_level_rms_threshold
                : 0.004,
        );
        setParakeetSkipLowLevelPeakAbsThreshold(
            typeof p?.skip_low_level_peak_abs_threshold === 'number'
                ? p.skip_low_level_peak_abs_threshold
                : 0.02,
        );
        setParakeetDropPunctOnly(p?.drop_punct_only !== false);
        setParakeetEncoderBackend(p?.encoder_backend === 'cpu_only' ? 'cpu_only' : 'auto');
        setParakeetPrecisionOverride(
            p?.precision_override === 'quality'
                ? 'quality'
                : p?.precision_override === 'balanced'
                  ? 'balanced'
                  : 'auto',
        );
    }, []);

    const reloadSettings = useCallback(async () => {
        const settings = await get();
        if (!settings) return;
        applySettings(settings);
    }, [applySettings, get]);

    useEffect(() => {
        void reloadSettings();
    }, [reloadSettings]);

    const setPersistedProfile = useCallback(
        async (next: AudioProfileId) => {
            setProfile(next);
            await persistProfile(next);
        },
        [persistProfile],
    );

    const setPersistedMicMode = useCallback(
        async (next: MicModeId) => {
            setMicMode(next);
            await persistMicMode(next);
        },
        [persistMicMode],
    );

    const setPersistedCaptureMode = useCallback(
        async (next: CaptureMode) => {
            setCaptureMode(next);
            await persistCaptureMode(next);
        },
        [persistCaptureMode],
    );

    const chooseOutputDir = useCallback(async () => {
        const selected = await openDialog({
            directory: true,
            multiple: false,
            title: 'Choose output directory',
        });
        if (typeof selected !== 'string') return;

        setOutputDir(selected);
        await persistOutputDir(selected);
    }, [persistOutputDir]);

    const setPersistedGainsDb = useCallback(
        async (next: { renderGainDb: number; micGainDb: number }) => {
            setRenderGainDb(next.renderGainDb);
            setMicGainDb(next.micGainDb);
            await persistGainsDb(next);
        },
        [persistGainsDb],
    );

    const setPersistedRenderDeviceId = useCallback(
        async (next: string | null) => {
            setRenderDeviceId(next);
            await persistRenderDeviceId(next);
        },
        [persistRenderDeviceId],
    );

    const setPersistedTranscriptionDefaults = useCallback(
        async (next: {
            modelRepoId: string;
            modelRevision: string;
            language: string;
            returnTimestamps: boolean;
            cpuThreads: number;
            chunkLenS: number;
            overlapS: number;
            parakeetTdt: {
                skipLowLevelEnabled: boolean;
                skipLowLevelRmsThreshold: number;
                skipLowLevelPeakAbsThreshold: number;
                dropPunctOnly: boolean;
                encoderBackend: 'auto' | 'cpu_only';
                precisionOverride: 'auto' | 'quality' | 'balanced';
            };
        }) => {
            setTranscriptionModelRepoId(next.modelRepoId);
            setTranscriptionModelRevision(next.modelRevision);
            setTranscriptionLanguage(next.language);
            setTranscriptionReturnTimestamps(next.returnTimestamps);
            setTranscriptionCpuThreads(next.cpuThreads);
            setTranscriptionChunkLenS(next.chunkLenS);
            setTranscriptionOverlapS(next.overlapS);
            setParakeetSkipLowLevelEnabled(next.parakeetTdt.skipLowLevelEnabled);
            setParakeetSkipLowLevelRmsThreshold(next.parakeetTdt.skipLowLevelRmsThreshold);
            setParakeetSkipLowLevelPeakAbsThreshold(next.parakeetTdt.skipLowLevelPeakAbsThreshold);
            setParakeetDropPunctOnly(next.parakeetTdt.dropPunctOnly);
            setParakeetEncoderBackend(next.parakeetTdt.encoderBackend);
            setParakeetPrecisionOverride(next.parakeetTdt.precisionOverride);
            await persistTranscriptionDefaults({
                model_repo_id: next.modelRepoId,
                model_revision: next.modelRevision.trim() ? next.modelRevision : null,
                language: next.language.trim() ? next.language : null,
                return_timestamps: next.returnTimestamps,
                cpu_threads: next.cpuThreads,
                chunk_len_s: next.chunkLenS,
                overlap_s: next.overlapS,
                parakeet_tdt: {
                    skip_low_level_enabled: next.parakeetTdt.skipLowLevelEnabled,
                    skip_low_level_rms_threshold: next.parakeetTdt.skipLowLevelRmsThreshold,
                    skip_low_level_peak_abs_threshold:
                        next.parakeetTdt.skipLowLevelPeakAbsThreshold,
                    drop_punct_only: next.parakeetTdt.dropPunctOnly,
                    encoder_backend: next.parakeetTdt.encoderBackend,
                    precision_override: next.parakeetTdt.precisionOverride,
                },
            });
        },
        [persistTranscriptionDefaults],
    );

    const resetPersistedSettings = useCallback(async () => {
        const settings = await persistReset();
        if (!settings) return false;
        applySettings(settings);
        return true;
    }, [applySettings, persistReset]);

    return {
        profile,
        micMode,
        outputDir,
        captureMode,
        renderGainDb,
        micGainDb,
        renderDeviceId,
        transcriptionDefaults: {
            modelRepoId: transcriptionModelRepoId,
            modelRevision: transcriptionModelRevision,
            language: transcriptionLanguage,
            returnTimestamps: transcriptionReturnTimestamps,
            cpuThreads: transcriptionCpuThreads,
            chunkLenS: transcriptionChunkLenS,
            overlapS: transcriptionOverlapS,
            parakeetTdt: {
                skipLowLevelEnabled: parakeetSkipLowLevelEnabled,
                skipLowLevelRmsThreshold: parakeetSkipLowLevelRmsThreshold,
                skipLowLevelPeakAbsThreshold: parakeetSkipLowLevelPeakAbsThreshold,
                dropPunctOnly: parakeetDropPunctOnly,
                encoderBackend: parakeetEncoderBackend,
                precisionOverride: parakeetPrecisionOverride,
            },
        },
        setPersistedProfile,
        setPersistedMicMode,
        setPersistedCaptureMode,
        chooseOutputDir,
        setPersistedGainsDb,
        setPersistedRenderDeviceId,
        setPersistedTranscriptionDefaults,
        resetPersistedSettings,
        reloadSettings,
    };
}
