import { useCallback, useEffect, useMemo, useState } from "react";

import type { AppSelection, CaptureMode, LogEntry } from "@/types";
import type {
  RecorderScreenActions,
  RecorderScreenData,
  RecorderScreenSettings,
} from "@/features/recorder/ui/RecorderScreen";
import { appQuit, recordingSetDebugLogEnabled, APP_EVENTS } from "@/shared/api";
import { emptyToNull } from "@/shared/strings";
import { useAudioWarnings } from "@/features/recorder/model/recording/useAudioWarnings";
import { useLevelMeters } from "@/features/recorder/model/recording/levelMeters/useLevelMeters";
import { useOutputDir } from "@/features/recorder/model/useOutputDir";
import { usePlatform } from "@/shared/hooks/usePlatform";
import { useTauriEvent } from "@/shared/hooks/useTauriEvent";
import { useRecording } from "@/features/recorder/model/useRecording";
import { useSettings } from "@/features/settings/model/useSettings";
import { useToasts } from "@/shared/hooks/useToasts";
import { useUiLogs } from "@/shared/hooks/useUiLogs";
import { useWindowsRenderDevices } from "@/features/recorder/model/windows/useWindowsRenderDevices";
import { useTranscription } from "@/features/transcription/model/useTranscription";
import { getCurrentWindow } from "@tauri-apps/api/window";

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
  const [debugLogEnabled, setDebugLogEnabled] = useState(false);
  const [mode, setMode] = useState<"record" | "transcribe">("record");
  const [quitOpen, setQuitOpen] = useState(false);
  const [quitPending, setQuitPending] = useState(false);

  const recordingBusy =
    recording.recordingState?.type === "Starting" || recording.recordingState?.type === "Recording";
  const transcriptionBusy = transcription.state?.type === "Running";
  const appBusy = recordingBusy || transcriptionBusy;

  useTauriEvent(APP_EVENTS.quitRequested, () => {
    // Tray "Quit" should never force-close if we're busy; bring up the same confirm flow.
    if (!appBusy) {
      void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
      return;
    }
    setQuitOpen(true);
  });

  useEffect(() => {
    if (!quitPending) return;
    if (appBusy) return;
    void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
  }, [appendUiError, appBusy, quitPending]);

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

  const mergedLogs: LogEntry[] = useMemo(() => {
    return [...recording.backendLogs, ...uiLogs].sort((a, b) => a.ts_ms - b.ts_ms);
  }, [recording.backendLogs, uiLogs]);

  const audioWarnings = useAudioWarnings({
    recordingState: recording.recordingState,
    micMode: settings.micMode,
    outputSample: levelMeters.outputSample,
    micSample: levelMeters.micSample,
    emit: toasts.pushToast,
    appendWarnLog: appendUiWarn,
  });

  const recorderScreenSettings: RecorderScreenSettings = {
    isWindows,
    profile: settings.profile,
    micMode: settings.micMode,
    renderGainDb: settings.renderGainDb,
    micGainDb: settings.micGainDb,
    renderDeviceId: settings.renderDeviceId,
    captureMode: settings.captureMode,
    outputDir: settings.outputDir,
    effectiveOutputDir: outputDir.effectiveOutputDir,
    outputDirResolveError: outputDir.resolveError,
    debugLogEnabled,
  };

  const recorderScreenData: RecorderScreenData = {
    recordingState: recording.recordingState,
    outputMeterSample: levelMeters.outputSample,
    micMeterSample: levelMeters.micSample,
    meterHistoryRef: levelMeters.historyRef,
    meterHistoryVersion: levelMeters.historyVersion,
    logs: mergedLogs,
    micLow: audioWarnings.warnings.micLow,
    renderDevices: renderDevices.devices,
  };

  const recorderScreenActions: RecorderScreenActions = {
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
    onClearOutputDir: () => void settings.clearOutputDir(),
    onOpenOutputDir: () => void outputDir.openResolvedDir(),
    onToggleDebugLog: (enabled) => {
      setDebugLogEnabled(enabled);
      void recordingSetDebugLogEnabled(enabled).catch((e) =>
        appendUiError(`recording_set_debug_log_enabled failed: ${String(e)}`),
      );
    },
    onStart: () => {
      if (settings.captureMode.type === "App" && settings.captureMode.selected_app == null) {
        setAppSelectModalOpen(true);
        return;
      }
      void startRecordingWithMode(settings.captureMode);
    },
    onStop: () => void recording.stopRecording(),
    onRepairWav: () => void recording.repairWav(),
    onResetRecording: () => void recording.resetRecording(),
  };

  const requestQuit = useCallback(() => {
    if (appBusy) {
      setQuitOpen(true);
      return;
    }
    void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
  }, [appBusy, appendUiError]);

  const cancelAndQuit = useCallback(() => {
    setQuitPending(true);
    setQuitOpen(true);
    if (recordingBusy) void recording.stopRecording();
    if (transcriptionBusy) void transcription.actions.cancel();
  }, [recordingBusy, recording, transcriptionBusy, transcription.actions]);

  const keepRunning = useCallback(() => {
    setQuitOpen(false);
    setQuitPending(false);
    const win = getCurrentWindow();
    void win.hide().catch(() => {});
  }, []);

  return {
    mode: {
      value: mode,
      set: setMode,
    },
    recorderScreen: {
      settings: recorderScreenSettings,
      data: recorderScreenData,
      actions: recorderScreenActions,
    },
    transcription,
    appSelectModal: {
      open: appSelectModalOpen,
      recordingState: recording.recordingState,
      onClose: () => setAppSelectModalOpen(false),
      onStart: async (selection: AppSelection) => {
        await startRecordingWithMode({ type: "App", selected_app: selection });
      },
      onCancel: () => void recording.stopRecording(),
    },
    toastStack: {
      toasts: toasts.toasts,
      onDismiss: toasts.dismissToast,
    },
    quitDialog: {
      open: quitOpen,
      quitting: quitPending,
      busy: {
        recording: recordingBusy,
        transcription: transcriptionBusy,
      },
      actions: {
        cancelAndQuit,
        keepRunning,
        close: () => setQuitOpen(false),
      },
    },
    globalActions: {
      onQuit: requestQuit,
    },
    errorBoundary: {
      title: "Qaptar UI crashed",
    },
  };
}
