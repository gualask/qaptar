import { useCallback } from "react";

import {
  transcriptionCancel,
  transcriptionRedoChunk,
  transcriptionResume,
  transcriptionStart,
} from "@/shared/api";

import {
  parseRedoChunkIndex,
  parseStartFromChunk,
  prepareRunMutationInput,
} from "./transcriptionLogic";
import {
  startArgsFromDraft,
  type ResumeRedoDraft,
  type TranscriptionConfigDraft,
} from "./transcriptionTypes";

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type Options = {
  safeInvoke: SafeInvoke;
  draft: TranscriptionConfigDraft;
  resumeRedo: ResumeRedoDraft;
  clearLiveChunks: () => void;
  setResumeRedoError: (message: string | null) => void;
  syncRunStatePath: (path: string | null) => void;
  refreshRunSummary: (path: string | null) => Promise<void>;
  refreshRuns: () => Promise<void>;
};

export function useTranscriptionRunActions(opts: Options) {
  const {
    safeInvoke,
    draft,
    resumeRedo,
    clearLiveChunks,
    setResumeRedoError,
    syncRunStatePath,
    refreshRunSummary,
    refreshRuns,
  } = opts;

  const refreshAfterRunMutation = useCallback(
    async (runPath: string) => {
      await refreshRunSummary(runPath);
      await refreshRuns();
    },
    [refreshRunSummary, refreshRuns],
  );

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

  return {
    start,
    cancel,
    resume,
    redoChunk,
  };
}
