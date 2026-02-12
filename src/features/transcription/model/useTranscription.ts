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
  withFinalTxtExtension,
} from "./transcriptionTypes";
import { canStartTranscription, hasExistingRun } from "./transcriptionLogic";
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
  const hasExistingRunValue = hasExistingRun(runSummary);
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

  const { chooseWav, chooseRunState, openRunState, openFinalTxt, openRunsDir } = useTranscriptionFileActions({
    safeInvoke,
    runStatePath,
    resumeRedoRunStatePath: resumeRedo.runStatePath,
    setWavPath: setWavPathAndClearRunSelection,
    syncRunStatePath,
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
    }),
    [
      chooseWav,
      setLanguage,
      setModelRepoId,
      setModelRevision,
      setReturnTimestamps,
      setWavPathAndClearRunSelection,
    ],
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
    supportedModels,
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
