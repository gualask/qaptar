import { useCallback, useMemo, useState } from "react";

import type { CaptureMode } from "@/types";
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
import { useRecorderScreen } from "@/app/model/useRecorderScreen";
import { useAppSelectFlow } from "@/app/model/useAppSelectFlow";
import type {
  TranscriptionMainActions,
  TranscriptionMainData,
} from "@/features/transcription/ui/TranscriptionMain";
import type {
  TranscriptionSidebarActions,
  TranscriptionSidebarData,
} from "@/features/transcription/ui/TranscriptionSidebarContent";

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
    uiLogs,
    clearUiLogs,
    appendUiWarn,
    appendUiError,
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

  const transcriptionSidebarData: TranscriptionSidebarData = useMemo(
    () => ({
      supportedModels: transcription.supportedModels,
      modelRepoId: transcription.draft.modelRepoId,
      modelRevision: transcription.draft.modelRevision,
      language: transcription.draft.language,
      returnTimestamps: transcription.draft.returnTimestamps,
      persistAsDefaults: transcription.persistAsDefaults,
      cpuThreads: transcription.draft.cpuThreads,
      chunkLenS: transcription.draft.chunkLenS,
      overlapS: transcription.draft.overlapS,
      parakeetTdt: transcription.draft.parakeetTdt,
      modelDownload: transcription.modelDownload,
      isRunning: transcription.isRunning,
    }),
    [
      transcription.supportedModels,
      transcription.draft.modelRepoId,
      transcription.draft.modelRevision,
      transcription.draft.language,
      transcription.draft.returnTimestamps,
      transcription.persistAsDefaults,
      transcription.draft.cpuThreads,
      transcription.draft.chunkLenS,
      transcription.draft.overlapS,
      transcription.draft.parakeetTdt,
      transcription.modelDownload,
      transcription.isRunning,
    ],
  );

  const transcriptionSidebarActions: TranscriptionSidebarActions = useMemo(
    () => ({
      onSelectModel: (next) => {
        transcription.actions.setModelRepoId(next.repoId);
        transcription.actions.setModelRevision(next.revision);
      },
      onChangeLanguage: transcription.actions.setLanguage,
      onChangeReturnTimestamps: transcription.actions.setReturnTimestamps,
      onChangePersistAsDefaults: transcription.actions.setPersistAsDefaults,
      onReleaseResources: transcription.actions.releaseResources,
      onCleanOldRuns: transcription.actions.cleanOldRuns,
      onChangeCpuThreads: transcription.actions.setCpuThreads,
      onChangeChunkLenS: transcription.actions.setChunkLenS,
      onChangeOverlapS: transcription.actions.setOverlapS,
      onChangeParakeetTdt: transcription.actions.setParakeetTdt,
    }),
    [transcription.actions],
  );

  const transcriptionMainData: TranscriptionMainData = useMemo(
    () => ({
      state: transcription.state,
      progress: transcription.progress,
      runStatePath: transcription.runStatePath,
      recordingState: recorderScreen.data.recordingState,
      logs: transcription.logs,
      canStart: transcription.canStart,
      selectedWavPath: transcription.draft.wavPath,
      liveChunks: transcription.liveChunks,
      runSummary: transcription.runSummary,
      runs: transcription.runs,
      resumeRedo: transcription.resumeRedo,
      resumeRedoError: transcription.resumeRedoError,
    }),
    [
      transcription.state,
      transcription.progress,
      transcription.runStatePath,
      recorderScreen.data.recordingState,
      transcription.logs,
      transcription.canStart,
      transcription.draft.wavPath,
      transcription.liveChunks,
      transcription.runSummary,
      transcription.runs,
      transcription.resumeRedo,
      transcription.resumeRedoError,
    ],
  );

  const transcriptionMainActions: TranscriptionMainActions = useMemo(
    () => ({
      onStart: transcription.actions.start,
      onCancel: transcription.actions.cancel,
      onChooseInputWav: transcription.actions.chooseWav,
      onClearInputWav: () => transcription.actions.setWavPath(null),
      onStopRecording: recorderScreen.actions.onStop,
      onClearSelectedRun: () => transcription.actions.setRunStatePath(null),
      onOpenOutputDir: transcription.actions.openOutputDir,
      onChooseRunState: transcription.actions.chooseRunState,
      onClearLogs: transcription.actions.clearLogs,
      onChangeResumeRedo: transcription.actions.setResumeRedo,
      onResume: transcription.actions.resume,
      onRedoChunk: transcription.actions.redoChunk,
      onRefreshRuns: transcription.actions.refreshRuns,
      onSelectRun: transcription.actions.selectRun,
      onDeleteRun: transcription.actions.deleteRun,
    }),
    [recorderScreen.actions.onStop, transcription.actions],
  );

  return {
    mode: {
      value: mode,
      set: setMode,
    },
    recorderScreen,
    transcription,
    transcriptionSidebar: {
      data: transcriptionSidebarData,
      actions: transcriptionSidebarActions,
    },
    transcriptionMain: {
      data: transcriptionMainData,
      actions: transcriptionMainActions,
    },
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
      title: "Qaptar UI crashed",
    },
  };
}
