import type { RefObject } from 'react';

import type {
    AudioProfileId,
    CaptureMode,
    LevelMeterSample,
    LogEntry,
    MicModeId,
    RecordingState,
    RenderDeviceInfo,
} from '@/types';

export type RecorderSettingsModel = {
    profile: AudioProfileId;
    micMode: MicModeId;
    renderGainDb: number;
    micGainDb: number;
    renderDeviceId: string | null;
    captureMode: CaptureMode;
    outputDir: string;
    setPersistedProfile: (next: AudioProfileId) => Promise<void>;
    setPersistedMicMode: (next: MicModeId) => Promise<void>;
    setPersistedCaptureMode: (next: CaptureMode) => Promise<void>;
    setPersistedGainsDb: (next: { renderGainDb: number; micGainDb: number }) => Promise<void>;
    setPersistedRenderDeviceId: (next: string | null) => Promise<void>;
    chooseOutputDir: () => Promise<void>;
};

export type OutputDirModel = {
    effectiveOutputDir: string;
    resolveError: string;
    openResolvedDir: () => Promise<void>;
};

export type RecordingModel = {
    recordingState: RecordingState | null;
    backendLogs: LogEntry[];
    clearLogs: () => Promise<void>;
    stopRecording: () => Promise<void>;
    forceStopRecording: () => Promise<void>;
    repairWav: () => Promise<void>;
    resetRecording: () => Promise<void>;
};

export type LevelMetersModel = {
    outputSample: LevelMeterSample | null;
    micSample: LevelMeterSample | null;
    historyRef: RefObject<{ output: number[]; mic: number[] }>;
    historyVersion: number;
};

export type RenderDevicesModel = {
    devices: RenderDeviceInfo[];
};

export type RecorderScreenModelParams = {
    isWindows: boolean;
    settings: RecorderSettingsModel;
    outputDir: OutputDirModel;
    recording: RecordingModel;
    levelMeters: LevelMetersModel;
    renderDevices: RenderDevicesModel;
    uiLogs: LogEntry[];
    clearUiLogs: () => void;
    appendUiWarn: (message: string) => void;
    appendUiError: (message: string) => void;
    pushToast: (level: 'info' | 'warn' | 'error', message: string) => void;
    startRecordingWithMode: (mode: CaptureMode) => Promise<void>;
    onRequestAppSelection: () => void;
};
