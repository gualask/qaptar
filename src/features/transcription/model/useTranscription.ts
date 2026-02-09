import { useCallback, useEffect, useMemo } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  TRANSCRIPTION_EVENTS,
  transcriptionCancel,
  transcriptionClearLogs,
  transcriptionComputeRunStatePath,
  transcriptionGetLogs,
  transcriptionGetRunsDir,
  transcriptionGetState,
  transcriptionRedoChunk,
  transcriptionReleaseResources,
  transcriptionResume,
  transcriptionStart,
} from "@/shared/api";
import { useBackendLogs } from "@/shared/hooks/useBackendLogs";
import { useSafeInvoke } from "@/shared/hooks/useSafeInvoke";

import {
  startArgsFromDraft,
  type TranscriptionDefaults,
  withFinalTxtExtension,
} from "./transcriptionTypes";
import {
  canStartTranscription,
  hasExistingRun,
  parseRedoChunkIndex,
  parseStartFromChunk,
  prepareRunMutationInput,
} from "./transcriptionLogic";
import { useTranscriptionDraft } from "./useTranscriptionDraft";
import { useTranscriptionEvents } from "./useTranscriptionEvents";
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

  useEffect(() => {
    void (async () => {
      const computedRunStatePath = await computeRunStatePathForDraft();
      if (computedRunStatePath) {
        syncRunStatePath(computedRunStatePath);
        await refreshRunSummary(computedRunStatePath);
      } else {
        syncRunStatePath(null);
        setRunSummary(null);
      }
    })();
  }, [computeRunStatePathForDraft, refreshRunSummary, setRunSummary, syncRunStatePath]);

  const isRunning = state?.type === "Running";
  const hasExistingRunValue = hasExistingRun(runSummary);
  const canStart = canStartTranscription(isRunning, draft, hasExistingRunValue);

  const chooseWav = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Choose WAV to transcribe",
      filters: [{ name: "WAV", extensions: ["wav"] }],
    });
    if (typeof selected !== "string") return;
    setWavPath(selected);
  }, [setWavPath]);

  const chooseRunState = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Choose transcription run state",
      filters: [{ name: "Run state JSON", extensions: ["json"] }],
    });
    if (typeof selected !== "string") return;
    syncRunStatePath(selected);
  }, [syncRunStatePath]);

  const start = useCallback(async () => {
    clearLiveChunks();
    const args = startArgsFromDraft(draft);
    if (!args) return;

    const runPath = await safeInvoke("transcription_start", () => transcriptionStart(args));
    if (!runPath) return;

    syncRunStatePath(runPath);
    await refreshRunSummary(runPath);
    await refreshRuns();
  }, [clearLiveChunks, draft, refreshRunSummary, refreshRuns, safeInvoke, syncRunStatePath]);

  const cancel = useCallback(async () => {
    await safeInvoke("transcription_cancel", transcriptionCancel);
  }, [safeInvoke]);

  const buildRunMutationInput = useCallback(() => {
    clearLiveChunks();
    setResumeRedoError(null);

    const prepared = prepareRunMutationInput(resumeRedo.runStatePath, resumeRedo.overridesJson);
    if (!prepared.ok) {
      setResumeRedoError(prepared.error);
      return null;
    }

    return prepared.value;
  }, [clearLiveChunks, resumeRedo.overridesJson, resumeRedo.runStatePath, setResumeRedoError]);

  const refreshAfterRunMutation = useCallback(
    async (runPath: string) => {
      await refreshRunSummary(runPath);
      await refreshRuns();
    },
    [refreshRunSummary, refreshRuns],
  );

  const openPathSafely = useCallback(
    async (path: string) => {
      const trimmedPath = path.trim();
      if (!trimmedPath) return;
      await safeInvoke("opener.open_path", () => openPath(trimmedPath));
    },
    [safeInvoke],
  );

  const resume = useCallback(async () => {
    const prepared = buildRunMutationInput();
    if (!prepared) return;

    const startFromChunk = parseStartFromChunk(resumeRedo.startFromChunk);
    if (!startFromChunk.ok) {
      setResumeRedoError(startFromChunk.error);
      return;
    }

    await safeInvoke("transcription_resume", () =>
      transcriptionResume({
        run_state_path: prepared.runPath,
        overrides: prepared.overrides,
        start_from_chunk: startFromChunk.value,
      }),
    );

    await refreshAfterRunMutation(prepared.runPath);
  }, [buildRunMutationInput, refreshAfterRunMutation, resumeRedo.startFromChunk, safeInvoke, setResumeRedoError]);

  const redoChunk = useCallback(async () => {
    const prepared = buildRunMutationInput();
    if (!prepared) return;

    const chunkIndex = parseRedoChunkIndex(resumeRedo.redoChunkIndex);
    if (!chunkIndex.ok) {
      setResumeRedoError(chunkIndex.error);
      return;
    }

    await safeInvoke("transcription_redo_chunk", () =>
      transcriptionRedoChunk({
        run_state_path: prepared.runPath,
        chunk_index: chunkIndex.value,
        overrides: prepared.overrides,
      }),
    );

    await refreshAfterRunMutation(prepared.runPath);
  }, [buildRunMutationInput, refreshAfterRunMutation, resumeRedo.redoChunkIndex, safeInvoke, setResumeRedoError]);

  const openRunState = useCallback(async () => {
    const runPath = resumeRedo.runStatePath.trim() || runStatePath?.trim() || "";
    await openPathSafely(runPath);
  }, [openPathSafely, resumeRedo.runStatePath, runStatePath]);

  const openFinalTxt = useCallback(async () => {
    const runPath = resumeRedo.runStatePath.trim() || runStatePath?.trim() || "";
    if (!runPath) return;
    await openPathSafely(withFinalTxtExtension(runPath));
  }, [openPathSafely, resumeRedo.runStatePath, runStatePath]);

  const openRunsDir = useCallback(async () => {
    const runsDirPath = await safeInvoke("transcription_get_runs_dir", transcriptionGetRunsDir);
    if (!runsDirPath) return;
    await openPathSafely(runsDirPath);
  }, [openPathSafely, safeInvoke]);

  const releaseResources = useCallback(async () => {
    await safeInvoke("transcription_release_resources", transcriptionReleaseResources);
  }, [safeInvoke]);

  const actions = useMemo(
    () => ({
      refreshState,
      refreshRuns,
      refreshLogs: logs.loadLogs,
      clearLogs: logs.clearLogs,
      setRunsQuery,
      selectRun,
      deleteRun,
      cleanOldRuns,
      chooseWav,
      chooseRunState,
      setWavPath,
      setModelRepoId,
      setModelRevision,
      setLanguage,
      setReturnTimestamps,
      start,
      cancel,
      setRunStatePath: syncRunStatePath,
      setResumeRedo,
      resume,
      redoChunk,
      openRunState,
      openFinalTxt,
      openRunsDir,
      releaseResources,
    }),
    [
      cancel,
      chooseRunState,
      chooseWav,
      logs.clearLogs,
      logs.loadLogs,
      openFinalTxt,
      openRunState,
      openRunsDir,
      redoChunk,
      refreshRuns,
      refreshState,
      releaseResources,
      resume,
      setLanguage,
      setModelRepoId,
      setModelRevision,
      setResumeRedo,
      setReturnTimestamps,
      setRunsQuery,
      setWavPath,
      syncRunStatePath,
      cleanOldRuns,
      deleteRun,
      selectRun,
      start,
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
