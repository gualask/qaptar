import { useMemo } from "react";

import type {
  RecorderScreenActions,
  RecorderScreenData,
  RecorderScreenSettings,
} from "@/features/recorder/ui/RecorderScreen";
import { useRecordingTimer } from "./useRecordingTimer";
import { isStartDisabled } from "@/shared/recordingUi";

function statusLabel(state: RecorderScreenData["recordingState"]) {
  if (!state) return { label: "Loading…", color: "text-slate-400" };
  if (state.type === "Idle") return { label: "Idle", color: "text-slate-400" };
  if (state.type === "Starting") return { label: "Starting…", color: "text-emerald-300" };
  if (state.type === "Recording") return { label: "Recording", color: "text-emerald-400" };
  return { label: "Error", color: "text-red-400" };
}

export function useRecorderWorkspaceHeaderModel(props: {
  settings: RecorderScreenSettings;
  data: RecorderScreenData;
  actions: RecorderScreenActions;
}) {
  const isRecording = props.data.recordingState?.type === "Recording";
  const isBusy =
    props.data.recordingState?.type === "Recording" ||
    props.data.recordingState?.type === "Starting";

  const timer = useRecordingTimer(isRecording);
  const status = useMemo(() => statusLabel(props.data.recordingState), [props.data.recordingState]);

  const startDisabled = isStartDisabled({
    isWindows: props.settings.isWindows,
    captureMode: props.settings.captureMode,
    recordingState: props.data.recordingState,
  });

  return {
    isRecording,
    isBusy,
    timerLabel: isRecording ? timer.label : "00:00:00",
    status,
    startDisabled: isBusy ? false : startDisabled,
    onPrimaryClick: isBusy ? props.actions.onStop : props.actions.onStart,
    primaryLabel: isBusy ? "Stop" : "Start",
    primaryVariant: isBusy ? ("danger" as const) : ("primary" as const),
    outputDirRowProps: {
      outputDir: props.settings.outputDir,
      effectiveOutputDir: props.settings.effectiveOutputDir,
      outputDirResolveError: props.settings.outputDirResolveError,
      onChooseOutputDir: props.actions.onChooseOutputDir,
      onClearOutputDir: props.actions.onClearOutputDir,
      onOpenOutputDir: props.actions.onOpenOutputDir,
    },
  };
}
