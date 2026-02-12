import { useCallback, useRef, useState } from "react";

import {
  transcriptionCleanOldRuns,
  transcriptionDeleteRun,
  transcriptionGetRunStateSummary,
  transcriptionListRuns,
} from "@/shared/api";

import { mapRunListItem, mapRunSummary } from "./transcriptionMapping";
import { DEFAULT_RESUME_REDO, RUNS_LIMIT, type ResumeRedoDraft, type RunListItem, type RunStateSummary } from "./transcriptionTypes";

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type Options = {
  safeInvoke: SafeInvoke;
  appendUiError: (message: string) => void;
};

export function useTranscriptionRuns(opts: Options) {
  const safeInvoke = opts.safeInvoke;
  const appendUiError = opts.appendUiError;

  const [runStatePath, setRunStatePath] = useState<string | null>(null);
  const [runSummary, setRunSummary] = useState<RunStateSummary | null>(null);
  const [runsQuery, setRunsQuery] = useState<string>("");
  const [runs, setRuns] = useState<RunListItem[]>([]);
  const [resumeRedo, setResumeRedo] = useState<ResumeRedoDraft>(DEFAULT_RESUME_REDO);
  const [resumeRedoError, setResumeRedoError] = useState<string | null>(null);

  const lastSkippedCorruptedRunsRef = useRef<number>(0);

  const syncRunStatePath = useCallback((path: string | null) => {
    setRunStatePath(path);
    setResumeRedo((current) => ({ ...current, runStatePath: path ?? "" }));
  }, []);

  const refreshRunSummary = useCallback(async (path: string | null) => {
    const trimmedPath = (path ?? "").trim();
    if (!trimmedPath) {
      setRunSummary(null);
      return;
    }
    try {
      const summary = await transcriptionGetRunStateSummary(trimmedPath);
      setRunSummary(mapRunSummary(summary));
    } catch {
      setRunSummary(null);
    }
  }, []);

  const refreshRuns = useCallback(async () => {
    const response = await safeInvoke("transcription_list_runs", () =>
      transcriptionListRuns({
        query: runsQuery.trim() ? runsQuery.trim() : null,
        limit: RUNS_LIMIT,
      }),
    );

    if (!response) return;

    if (response.skipped_corrupted > 0 && response.skipped_corrupted !== lastSkippedCorruptedRunsRef.current) {
      appendUiError(
        `Skipped ${response.skipped_corrupted} corrupted transcription run` +
          `${response.skipped_corrupted === 1 ? "" : "s"} in runs directory.`,
      );
    }
    lastSkippedCorruptedRunsRef.current = response.skipped_corrupted;

    setRuns(response.items.map(mapRunListItem));
  }, [appendUiError, runsQuery, safeInvoke]);

  const selectRun = useCallback(
    async (path: string) => {
      syncRunStatePath(path);
      setResumeRedoError(null);
      await refreshRunSummary(path);
    },
    [refreshRunSummary, setResumeRedoError, syncRunStatePath],
  );

  const deleteRun = useCallback(
    async (path: string) => {
      await safeInvoke("transcription_delete_run", () => transcriptionDeleteRun(path));
      if (runStatePath?.trim() === path.trim()) {
        syncRunStatePath(null);
        setRunSummary(null);
        setResumeRedoError(null);
      }
      await refreshRuns();
    },
    [refreshRuns, runStatePath, safeInvoke, setResumeRedoError, syncRunStatePath],
  );

  const cleanOldRuns = useCallback(async () => {
    await safeInvoke("transcription_clean_old_runs", () => transcriptionCleanOldRuns(RUNS_LIMIT));
    await refreshRuns();
  }, [refreshRuns, safeInvoke]);

  return {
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
  };
}
