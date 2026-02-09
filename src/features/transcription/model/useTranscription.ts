import { useCallback, useEffect, useMemo } from "react";
import {
  TRANSCRIPTION_EVENTS,
  transcriptionClearLogs,
  transcriptionComputeRunStatePath,
  transcriptionGetLogs,
  transcriptionGetState,
  transcriptionReleaseResources,
} from "@/shared/api";
import { useBackendLogs } from "@/shared/hooks/useBackendLogs";
import { useSafeInvoke } from "@/shared/hooks/useSafeInvoke";

import {
  startArgsFromDraft,
  type TranscriptionDefaults,
  withFinalTxtExtension,
} from "./transcriptionTypes";
import { canStartTranscription, hasExistingRun } from "./transcriptionLogic";
import { useTranscriptionDraft } from "./useTranscriptionDraft";
import { useTranscriptionEvents } from "./useTranscriptionEvents";
import { useTranscriptionFileActions } from "./useTranscriptionFileActions";
import { useTranscriptionRunActions } from "./useTranscriptionRunActions";
import { useTranscriptionRuns } from "./useTranscriptionRuns";

export type {
  ChunkUiStatus,
  ResumeRedoDraft,
  RunListItem,
  RunStateSummary,
  TranscriptionConfigDraft,
} from "./transcriptionTypes";

export function useTranscription(
  appendUiError: (message: string) => void,
  opts: {
    defaults: TranscriptionDefaults;
    persistDefaults: (next: TranscriptionDefaults) => Promise<void>;
  },
) {
  const safeInvoke = useSafeInvoke(appendUiError);
  const logs = useBackendLogs(appendUiError, {
    eventName: TRANSCRIPTION_EVENTS.log,
    getLogs: transcriptionGetLogs,
    clearLogs: transcriptionClearLogs,
  });
  const { state, progress, modelDownload, liveChunks, setState, clearLiveChunks } = useTranscriptionEvents();

  const {
    draft,
    setWavPath,
    setModelRepoId,
    setModelRevision,
    setLanguage,
    setReturnTimestamps,
  } = useTranscriptionDraft(opts);

  const {
    runStatePath,
    runSummary,
    runsQuery,
    runs,
    resumeRedo,
    resumeRedoError,
    setRunSummary,
    setRunsQuery,
    setResumeRedo,
    setResumeRedoError,
    syncRunStatePath,
    refreshRunSummary,
    refreshRuns,
    selectRun,
    deleteRun,
    cleanOldRuns,
  } = useTranscriptionRuns({ safeInvoke, appendUiError });

  const refreshState = useCallback(async () => {
    const nextState = await safeInvoke("transcription_get_state", transcriptionGetState);
    if (nextState) setState(nextState);
  }, [safeInvoke, setState]);

  const computeRunStatePathForDraft = useCallback(async () => {
    const args = startArgsFromDraft(draft);
    if (!args) return null;
    return safeInvoke("transcription_compute_run_state_path", () => transcriptionComputeRunStatePath(args));
  }, [draft, safeInvoke]);

  useEffect(() => {
    void refreshState();
  }, [refreshState]);

  useEffect(() => {
    const timeout = setTimeout(() => {
      void refreshRuns();
    }, 250);
    return () => clearTimeout(timeout);
  }, [refreshRuns]);

  const syncRunStateFromDraft = useCallback(async () => {
    const computedRunStatePath = await computeRunStatePathForDraft();
    if (computedRunStatePath) {
      syncRunStatePath(computedRunStatePath);
      await refreshRunSummary(computedRunStatePath);
    } else {
      syncRunStatePath(null);
      setRunSummary(null);
    }
  }, [computeRunStatePathForDraft, refreshRunSummary, setRunSummary, syncRunStatePath]);

  useEffect(() => {
    void syncRunStateFromDraft();
  }, [syncRunStateFromDraft]);

  const isRunning = state?.type === "Running";
  const hasExistingRunValue = hasExistingRun(runSummary);
  const canStart = canStartTranscription(isRunning, draft, hasExistingRunValue);

  const { start, cancel, resume, redoChunk } = useTranscriptionRunActions({
    safeInvoke,
    draft,
    resumeRedo,
    clearLiveChunks,
    setResumeRedoError,
    syncRunStatePath,
    refreshRunSummary,
    refreshRuns,
  });

  const { chooseWav, chooseRunState, openRunState, openFinalTxt, openRunsDir } = useTranscriptionFileActions({
    safeInvoke,
    runStatePath,
    resumeRedoRunStatePath: resumeRedo.runStatePath,
    setWavPath,
    syncRunStatePath,
  });

  const releaseResources = useCallback(async () => {
    await safeInvoke("transcription_release_resources", transcriptionReleaseResources);
  }, [safeInvoke]);

  const lifecycleActions = useMemo(
    () => ({
      refreshState,
      refreshRuns,
      refreshLogs: logs.loadLogs,
      clearLogs: logs.clearLogs,
      releaseResources,
    }),
    [logs.clearLogs, logs.loadLogs, refreshRuns, refreshState, releaseResources],
  );

  const settingsActions = useMemo(
    () => ({
      chooseWav,
      setWavPath,
      setModelRepoId,
      setModelRevision,
      setLanguage,
      setReturnTimestamps,
    }),
    [chooseWav, setLanguage, setModelRepoId, setModelRevision, setReturnTimestamps, setWavPath],
  );

  const runManagementActions = useMemo(
    () => ({
      setRunsQuery,
      selectRun,
      deleteRun,
      cleanOldRuns,
      chooseRunState,
      setRunStatePath: syncRunStatePath,
      setResumeRedo,
      openRunState,
      openFinalTxt,
      openRunsDir,
    }),
    [
      cleanOldRuns,
      chooseRunState,
      deleteRun,
      openFinalTxt,
      openRunState,
      openRunsDir,
      selectRun,
      setResumeRedo,
      setRunsQuery,
      syncRunStatePath,
    ],
  );

  const runOperationActions = useMemo(
    () => ({
      start,
      cancel,
      resume,
      redoChunk,
    }),
    [cancel, redoChunk, resume, start],
  );

  const actions = useMemo(
    () => ({
      ...lifecycleActions,
      ...settingsActions,
      ...runManagementActions,
      ...runOperationActions,
    }),
    [
      lifecycleActions,
      settingsActions,
      runManagementActions,
      runOperationActions,
    ],
  );

  return {
    state,
    progress,
    modelDownload,
    logs: logs.backendLogs,
    runStatePath,
    runSummary,
    liveChunks,
    runsQuery,
    runs,
    draft,
    isRunning,
    canStart,
    hasExistingRun: hasExistingRunValue,
    resumeRedo,
    resumeRedoError,
    finalTxtPath: withFinalTxtExtension(runStatePath ?? ""),
    actions,
  };
}
