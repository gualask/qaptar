import { useCallback, useState } from "react";

import type { AppSelector, CaptureMode } from "@/types";
import { emptyToNull } from "@/shared/strings";
import { useLevelMeters } from "@/features/recorder/model/recording/levelMeters/useLevelMeters";
import { useOutputDir } from "@/features/recorder/model/useOutputDir";
import { usePlatform } from "@/shared/hooks/usePlatform";
import { useRecording } from "@/features/recorder/model/useRecording";
import { useSettings } from "@/features/settings/model/useSettings";
import { useToasts } from "@/shared/hooks/useToasts";
import { useUiLogs } from "@/shared/hooks/useUiLogs";
import { useWindowsRenderDevices } from "@/features/recorder/model/windows/useWindowsRenderDevices";
import { useTranscription } from "@/features/transcription/model/useTranscription";
import { useQuitFlow } from "@/app/model/useQuitFlow";
import { useResetSettingsFlow } from "@/app/model/useResetSettingsFlow";
import { useRecorderScreenModel } from "@/app/model/useRecorderScreenModel";

export function useAppModel() {
  const { uiLogs, appendUiWarn, appendUiError, clearUiLogs } = useUiLogs();
  const toasts = useToasts({ durationMs: 4500 });
  const { isWindows } = usePlatform(appendUiError);

  const settings = useSettings(appendUiError, { isWindows });
  const renderDevices = useWindowsRenderDevices(appendUiError, { enabled: isWindows });
  const outputDir = useOutputDir(appendUiError, settings.outputDir);
  const recording = useRecording(appendUiError);
  const levelMeters = useLevelMeters(appendUiError, {
    recordingState: recording.recordingState,
  });
  const transcription = useTranscription(appendUiError, {
    defaults: settings.transcriptionDefaults,
    persistDefaults: settings.setPersistedTranscriptionDefaults,
  });

  const [appSelectModalOpen, setAppSelectModalOpen] = useState(false);
  const [mode, setMode] = useState<"record" | "transcribe">("record");

  const recordingBusy =
    recording.recordingState?.type === "Starting" || recording.recordingState?.type === "Recording";
  const transcriptionBusy = transcription.state?.type === "Running";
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
    [recording, settings.micMode, settings.outputDir, settings.profile, settings.renderDeviceId],
  );

  const recorderScreen = useRecorderScreenModel({
    isWindows,
    settings,
    outputDir,
    recording,
    levelMeters,
    renderDevices,
    uiLogs,
    clearUiLogs,
    appendUiWarn,
    appendUiError,
    pushToast: toasts.pushToast,
    startRecordingWithMode,
    onRequestAppSelection: () => setAppSelectModalOpen(true),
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

  return {
    mode: {
      value: mode,
      set: setMode,
    },
    recorderScreen,
    transcription,
    appSelectModal: {
      open: appSelectModalOpen,
      recordingState: recording.recordingState,
      onClose: () => setAppSelectModalOpen(false),
      onStart: async (selection: AppSelector) => {
        await startRecordingWithMode({ type: "App", selected_app: selection });
      },
      onCancel: () => void recording.stopRecording(),
    },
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
      title: "Qaptar UI crashed",
    },
  };
}
