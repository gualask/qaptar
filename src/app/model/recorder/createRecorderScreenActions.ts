import type { RecorderScreenActions } from '@/features/recorder/ui/RecorderScreen';
import { recordingSetDebugLogEnabled } from '@/shared/api';
import type { CaptureMode } from '@/types';
import type { OutputDirModel, RecorderSettingsModel, RecordingModel } from './types';

export function createRecorderScreenActions(params: {
    settings: RecorderSettingsModel;
    outputDir: OutputDirModel;
    recording: RecordingModel;
    clearUiLogs: () => void;
    appendUiError: (message: string) => void;
    startRecordingWithMode: (mode: CaptureMode) => Promise<void>;
    onRequestAppSelection: () => void;
    setDebugLogEnabled: (enabled: boolean) => void;
}): RecorderScreenActions {
    const {
        settings,
        outputDir,
        recording,
        clearUiLogs,
        appendUiError,
        startRecordingWithMode,
        onRequestAppSelection,
        setDebugLogEnabled,
    } = params;

    return {
        onClearLogs: () => {
            clearUiLogs();
            void recording.clearLogs();
        },
        onChangeProfile: (next) => void settings.setPersistedProfile(next),
        onChangeMicMode: (next) => void settings.setPersistedMicMode(next),
        onChangeCaptureMode: (next) => void settings.setPersistedCaptureMode(next),
        onChangeGainsDb: (next) => void settings.setPersistedGainsDb(next),
        onChangeRenderDeviceId: (next) => void settings.setPersistedRenderDeviceId(next),
        onChooseOutputDir: () => void settings.chooseOutputDir(),
        onOpenOutputDir: () => void outputDir.openResolvedDir(),
        onToggleDebugLog: (enabled) => {
            setDebugLogEnabled(enabled);
            void recordingSetDebugLogEnabled(enabled).catch((e) =>
                appendUiError(`recording_set_debug_log_enabled failed: ${String(e)}`),
            );
        },
        onStart: () => {
            if (settings.captureMode.type === 'App' && settings.captureMode.selected_app == null) {
                onRequestAppSelection();
                return;
            }
            void startRecordingWithMode(settings.captureMode);
        },
        onStop: () => void recording.stopRecording(),
        onForceStop: () => void recording.forceStopRecording(),
        onRepairWav: () => void recording.repairWav(),
        onResetRecording: () => {
            clearUiLogs();
            void recording.resetRecording();
        },
    };
}
