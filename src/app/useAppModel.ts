import { useCallback, useState } from 'react';
import { useAppScopedUiLogs } from '@/app/model/useAppScopedUiLogs';
import { useAppSelectFlow } from '@/app/model/useAppSelectFlow';
import { useQuitFlow } from '@/app/model/useQuitFlow';
import { useRecorderScreen } from '@/app/model/useRecorderScreen';
import { useResetSettingsFlow } from '@/app/model/useResetSettingsFlow';
import { useTranscriptionBindings } from '@/app/model/useTranscriptionBindings';
import { useLevelMeters } from '@/features/recorder/model/recording/levelMeters/useLevelMeters';
import { useOutputDir } from '@/features/recorder/model/useOutputDir';
import { useRecording } from '@/features/recorder/model/useRecording';
import { useWindowsRenderDevices } from '@/features/recorder/model/windows/useWindowsRenderDevices';
import { useSettings } from '@/features/settings/model/useSettings';
import { useTranscription } from '@/features/transcription/model/useTranscription';
import { usePlatform } from '@/shared/hooks/usePlatform';
import { useToasts } from '@/shared/hooks/useToasts';
import { emptyToNull } from '@/shared/strings';
import type { CaptureMode } from '@/types';

export function useAppModel() {
    const {
        appendUiError,
        appendRecorderUiWarn,
        appendRecorderUiError,
        appendTranscriptionUiError,
        recordingUiLogs,
        transcriptionUiLogs,
        clearRecorderUiLogs,
        clearTranscriptionUiLogs,
    } = useAppScopedUiLogs();
    const toasts = useToasts({ durationMs: 4500 });
    const { isWindows } = usePlatform(appendUiError);

    const settings = useSettings(appendUiError, { isWindows });
    const renderDevices = useWindowsRenderDevices(appendUiError, { enabled: isWindows });
    const outputDir = useOutputDir(appendUiError, settings.outputDir);
    const recording = useRecording(appendRecorderUiError);
    const levelMeters = useLevelMeters(appendRecorderUiError, {
        recordingState: recording.recordingState,
    });
    const transcription = useTranscription(appendTranscriptionUiError, {
        defaults: settings.transcriptionDefaults,
        persistDefaults: settings.setPersistedTranscriptionDefaults,
    });

    const [mode, setMode] = useState<'record' | 'transcribe'>('record');

    const recordingBusy =
        recording.recordingState?.type === 'Starting' ||
        recording.recordingState?.type === 'Recording' ||
        recording.recordingState?.type === 'Stopping';
    const transcriptionBusy = transcription.state?.type === 'Running';
    const appBusy = recordingBusy || transcriptionBusy;

    const startRecordingWithMode = useCallback(
        async (mode: CaptureMode) => {
            await recording.startRecording({
                profile: settings.profile,
                mode,
                micMode: settings.micMode,
                outDir: emptyToNull(settings.outputDir),
                renderDeviceId: settings.renderDeviceId,
            });
        },
        [
            recording,
            settings.micMode,
            settings.outputDir,
            settings.profile,
            settings.renderDeviceId,
        ],
    );

    const appSelectFlow = useAppSelectFlow({
        recordingState: recording.recordingState,
        startRecordingWithMode,
        stopRecording: recording.stopRecording,
    });

    const recorderScreen = useRecorderScreen({
        isWindows,
        settings,
        outputDir,
        recording,
        levelMeters,
        renderDevices,
        uiLogs: recordingUiLogs,
        clearUiLogs: clearRecorderUiLogs,
        appendUiWarn: appendRecorderUiWarn,
        appendUiError: appendRecorderUiError,
        pushToast: toasts.pushToast,
        startRecordingWithMode,
        onRequestAppSelection: appSelectFlow.openModal,
    });

    const quitFlow = useQuitFlow({
        appBusy,
        recordingBusy,
        transcriptionBusy,
        appendUiError,
        stopRecording: recording.stopRecording,
        cancelTranscription: transcription.actions.cancel,
    });

    const resetSettingsFlow = useResetSettingsFlow({
        appBusy,
        resetPersistedSettings: settings.resetPersistedSettings,
        pushToast: toasts.pushToast,
    });
    const transcriptionBindings = useTranscriptionBindings({
        transcription,
        transcriptionUiLogs,
        clearTranscriptionUiLogs,
    });

    return {
        mode: {
            value: mode,
            set: setMode,
        },
        recorderScreen,
        transcription,
        transcriptionSidebar: transcriptionBindings.transcriptionSidebar,
        transcriptionMain: transcriptionBindings.transcriptionMain,
        appSelectModal: appSelectFlow.appSelectModal,
        toastStack: {
            toasts: toasts.toasts,
            onDismiss: toasts.dismissToast,
        },
        quitDialog: quitFlow.quitDialog,
        resetSettingsDialog: resetSettingsFlow.resetSettingsDialog,
        globalActions: {
            onQuit: quitFlow.requestQuit,
            onResetSettings: resetSettingsFlow.requestResetSettings,
        },
        errorBoundary: {
            title: 'Qaptar UI crashed',
        },
    };
}
