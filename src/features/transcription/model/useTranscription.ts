import { useCallback, useEffect, useMemo, useState } from "react";
import {
  TRANSCRIPTION_EVENTS,
  transcriptionClearLogs,
  transcriptionGetLogs,
  transcriptionListSupportedModels,
  transcriptionGetState,
  transcriptionReleaseResources,
} from "@/shared/api";
import { useBackendLogs } from "@/shared/hooks/useBackendLogs";
import { useSafeInvoke } from "@/shared/hooks/useSafeInvoke";

import {
  type SupportedTranscriptionModel,
  type TranscriptionDefaults,
} from "./transcriptionTypes";
import { canStartTranscription } from "./transcriptionLogic";
import { useTranscriptionDraft } from "./useTranscriptionDraft";
import { useTranscriptionEvents } from "./useTranscriptionEvents";
import { useTranscriptionFileActions } from "./useTranscriptionFileActions";
import { useTranscriptionRunActions } from "./useTranscriptionRunActions";
import { useTranscriptionRuns } from "./useTranscriptionRuns";
import { mapSupportedModel } from "./transcriptionMapping";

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
  const [persistAsDefaults, setPersistAsDefaults] = useState<boolean>(true);
  const [supportedModels, setSupportedModels] = useState<SupportedTranscriptionModel[]>([]);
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
    setCpuThreads,
    setChunkLenS,
    setOverlapS,
    setParakeetTdt,
  } = useTranscriptionDraft({ ...opts, persistEnabled: persistAsDefaults });

  const {
    runStatePath,
    runSummary,
    runs,
    resumeRedo,
    resumeRedoError,
    setRunSummary,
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

  const refreshSupportedModels = useCallback(async () => {
    const models = await safeInvoke("transcription_list_supported_models", transcriptionListSupportedModels);
    if (!models) return;
    setSupportedModels(models.map(mapSupportedModel));
  }, [safeInvoke]);

  const setWavPathAndClearRunSelection = useCallback(
    (nextWavPath: string | null) => {
      setWavPath(nextWavPath);
      syncRunStatePath(null);
      setRunSummary(null);
      setResumeRedoError(null);
    },
    [setResumeRedoError, setRunSummary, setWavPath, syncRunStatePath],
  );

  const selectRunAndSyncWav = useCallback(
    async (path: string) => {
      const trimmedPath = path.trim();
      if (!trimmedPath) {
        await selectRun("");
        return;
      }
      const selectedRun = runs.find((run) => run.runStatePath === trimmedPath);
      if (selectedRun?.wavPath) {
        setWavPath(selectedRun.wavPath);
      }
      await selectRun(trimmedPath);
    },
    [runs, selectRun, setWavPath],
  );

  useEffect(() => {
    if (!runStatePath) return;
    if (!runSummary?.wavPath) return;
    setWavPath(runSummary.wavPath);
  }, [runStatePath, runSummary?.wavPath, setWavPath]);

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
    void refreshSupportedModels();
  }, [refreshSupportedModels]);

  useEffect(() => {
    if (supportedModels.length === 0) return;

    const normalizedRepoId = draft.modelRepoId.trim();
    const normalizedRevision = draft.modelRevision.trim();
    const isSupportedSelection = supportedModels.some(
      (model) => model.repoId === normalizedRepoId && model.revision === normalizedRevision,
    );
    if (isSupportedSelection) return;

    const fallback = supportedModels[0];
    setModelRepoId(fallback.repoId);
    setModelRevision(fallback.revision);
  }, [draft.modelRepoId, draft.modelRevision, setModelRepoId, setModelRevision, supportedModels]);

  const isRunning = state?.type === "Running";
  const selectedRunWavPath = useMemo(
    () => runs.find((run) => run.runStatePath === runStatePath)?.wavPath ?? null,
    [runStatePath, runs],
  );
  const outputWavPath = runSummary?.wavPath ?? selectedRunWavPath ?? draft.wavPath ?? null;
  const hasSupportedSelectedModel = supportedModels.some(
    (model) => model.repoId === draft.modelRepoId.trim() && model.revision === draft.modelRevision.trim(),
  );
  const canStart = canStartTranscription(isRunning, draft) && hasSupportedSelectedModel;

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

  const { chooseWav, chooseRunState, openOutputDir } = useTranscriptionFileActions({
    safeInvoke,
    outputWavPath,
    setWavPath: setWavPathAndClearRunSelection,
    onSelectRunPath: selectRunAndSyncWav,
  });

  const releaseResources = useCallback(async () => {
    await safeInvoke("transcription_release_resources", transcriptionReleaseResources);
  }, [safeInvoke]);

  const lifecycleActions = useMemo(
    () => ({
      refreshState,
      refreshRuns,
      refreshSupportedModels,
      refreshLogs: logs.loadLogs,
      clearLogs: logs.clearLogs,
      releaseResources,
    }),
    [logs.clearLogs, logs.loadLogs, refreshRuns, refreshState, refreshSupportedModels, releaseResources],
  );

  const settingsActions = useMemo(
    () => ({
      chooseWav,
      setWavPath: setWavPathAndClearRunSelection,
      setModelRepoId,
      setModelRevision,
      setLanguage,
      setReturnTimestamps,
      setCpuThreads,
      setChunkLenS,
      setOverlapS,
      setParakeetTdt,
      setPersistAsDefaults,
    }),
    [
      chooseWav,
      setLanguage,
      setModelRepoId,
      setModelRevision,
      setReturnTimestamps,
      setCpuThreads,
      setWavPathAndClearRunSelection,
      setChunkLenS,
      setOverlapS,
      setParakeetTdt,
      setPersistAsDefaults,
    ],
  );

  const runManagementActions = useMemo(
    () => ({
      selectRun: selectRunAndSyncWav,
      deleteRun,
      cleanOldRuns,
      chooseRunState,
      setRunStatePath: syncRunStatePath,
      setResumeRedo,
      openOutputDir,
    }),
    [
      cleanOldRuns,
      chooseRunState,
      deleteRun,
      openOutputDir,
      selectRunAndSyncWav,
      setResumeRedo,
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
    runs,
    supportedModels,
    draft,
    persistAsDefaults,
    isRunning,
    canStart,
    resumeRedo,
    resumeRedoError,
    actions,
  };
}
