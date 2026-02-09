import { useMemo, useState } from "react";
import type { RefObject } from "react";

import type {
  AudioProfileId,
  CaptureMode,
  LevelMeterSample,
  LogEntry,
  MicModeId,
  RecordingState,
  RenderDeviceInfo,
} from "@/types";
import type {
  RecorderScreenActions,
  RecorderScreenData,
  RecorderScreenSettings,
} from "@/features/recorder/ui/RecorderScreen";
import { useAudioWarnings } from "@/features/recorder/model/recording/useAudioWarnings";
import { recordingSetDebugLogEnabled } from "@/shared/api";

export function useRecorderScreenModel(params: {
  isWindows: boolean;
  settings: {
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
    clearOutputDir: () => Promise<void>;
  };
  outputDir: {
    effectiveOutputDir: string;
    resolveError: string;
    openResolvedDir: () => Promise<void>;
  };
  recording: {
    recordingState: RecordingState | null;
    backendLogs: LogEntry[];
    clearLogs: () => Promise<void>;
    stopRecording: () => Promise<void>;
    repairWav: () => Promise<void>;
    resetRecording: () => Promise<void>;
  };
  levelMeters: {
    outputSample: LevelMeterSample | null;
    micSample: LevelMeterSample | null;
    historyRef: RefObject<{ output: number[]; mic: number[] }>;
    historyVersion: number;
  };
  renderDevices: {
    devices: RenderDeviceInfo[];
  };
  uiLogs: LogEntry[];
  clearUiLogs: () => void;
  appendUiWarn: (message: string) => void;
  appendUiError: (message: string) => void;
  pushToast: (level: "info" | "warn" | "error", message: string) => void;
  startRecordingWithMode: (mode: CaptureMode) => Promise<void>;
  onRequestAppSelection: () => void;
}) {
  const {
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
    pushToast,
    startRecordingWithMode,
    onRequestAppSelection,
  } = params;
  const [debugLogEnabled, setDebugLogEnabled] = useState(false);

  const mergedLogs: LogEntry[] = useMemo(() => {
    return [...recording.backendLogs, ...uiLogs].sort((a, b) => a.ts_ms - b.ts_ms);
  }, [recording.backendLogs, uiLogs]);

  const audioWarnings = useAudioWarnings({
    recordingState: recording.recordingState,
    micMode: settings.micMode,
    outputSample: levelMeters.outputSample,
    micSample: levelMeters.micSample,
    emit: pushToast,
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
        onRequestAppSelection();
        return;
      }
      void startRecordingWithMode(settings.captureMode);
    },
    onStop: () => void recording.stopRecording(),
    onRepairWav: () => void recording.repairWav(),
    onResetRecording: () => void recording.resetRecording(),
  };

  return {
    settings: recorderScreenSettings,
    data: recorderScreenData,
    actions: recorderScreenActions,
  };
}
