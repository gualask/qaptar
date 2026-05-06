import { useMemo, useState } from 'react';
import { buildRecorderScreenData } from '@/app/model/recorder/buildRecorderScreenData';
import { buildRecorderScreenSettings } from '@/app/model/recorder/buildRecorderScreenSettings';
import { createRecorderScreenActions } from '@/app/model/recorder/createRecorderScreenActions';
import type { RecorderScreenModelParams } from '@/app/model/recorder/types';
import { useAudioWarnings } from '@/features/recorder/model/recording/useAudioWarnings';
import type { LogEntry } from '@/types';

export function useRecorderScreen(params: RecorderScreenModelParams) {
    const [debugLogEnabled, setDebugLogEnabled] = useState(false);

    const mergedLogs: LogEntry[] = useMemo(() => {
        return [...params.recording.backendLogs, ...params.uiLogs].sort(
            (a, b) => a.ts_ms - b.ts_ms,
        );
    }, [params.recording.backendLogs, params.uiLogs]);

    const audioWarnings = useAudioWarnings({
        recordingState: params.recording.recordingState,
        micMode: params.settings.micMode,
        outputSample: params.levelMeters.outputSample,
        micSample: params.levelMeters.micSample,
        emit: params.pushToast,
        appendWarnLog: params.appendUiWarn,
    });

    const settings = useMemo(
        () =>
            buildRecorderScreenSettings({
                isWindows: params.isWindows,
                settings: params.settings,
                outputDir: params.outputDir,
                debugLogEnabled,
            }),
        [params.isWindows, params.settings, params.outputDir, debugLogEnabled],
    );

    const data = useMemo(
        () =>
            buildRecorderScreenData({
                recording: params.recording,
                levelMeters: params.levelMeters,
                logs: mergedLogs,
                micLow: audioWarnings.warnings.micLow,
                renderDevices: params.renderDevices,
            }),
        [
            params.recording,
            params.levelMeters,
            mergedLogs,
            audioWarnings.warnings.micLow,
            params.renderDevices,
        ],
    );

    const actions = useMemo(
        () =>
            createRecorderScreenActions({
                settings: params.settings,
                outputDir: params.outputDir,
                recording: params.recording,
                clearUiLogs: params.clearUiLogs,
                appendUiError: params.appendUiError,
                startRecordingWithMode: params.startRecordingWithMode,
                onRequestAppSelection: params.onRequestAppSelection,
                setDebugLogEnabled,
            }),
        [
            params.settings,
            params.outputDir,
            params.recording,
            params.clearUiLogs,
            params.appendUiError,
            params.startRecordingWithMode,
            params.onRequestAppSelection,
        ],
    );

    return { settings, data, actions };
}
