import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import type {
  ModelDownloadProgress,
  TranscriptionChunkEvent,
  TranscriptionProgress,
  TranscriptionState,
} from "@/types";
import {
  transcriptionCancel,
  transcriptionComputeRunStatePath,
  transcriptionGetState,
  transcriptionGetLogs,
  transcriptionClearLogs,
  transcriptionGetRunsDir,
  transcriptionReleaseResources,
  transcriptionGetRunStateSummary,
  transcriptionListRuns,
  transcriptionDeleteRun,
  transcriptionCleanOldRuns,
  transcriptionRedoChunk,
  transcriptionResume,
  transcriptionStart,
  TRANSCRIPTION_EVENTS,
  type TranscriptionStartArgs,
} from "@/shared/api";
import { useBackendLogs } from "@/shared/hooks/useBackendLogs";
import { useSafeInvoke } from "@/shared/hooks/useSafeInvoke";
import { useTauriEvent } from "@/shared/hooks/useTauriEvent";

export type TranscriptionConfigDraft = {
  wavPath: string | null;
  modelRepoId: string;
  modelRevision: string;
  language: string;
  returnTimestamps: boolean;
};

const DEFAULT_MODEL_REPO_ID = "onnx-community/whisper-tiny-ONNX";
const RUNS_LIMIT = 8;
const LIVE_CHUNKS_LIMIT = 200;

function trimToNull(value: string): string | null {
  const t = value.trim();
  return t.length === 0 ? null : t;
}

export type ResumeRedoDraft = {
  runStatePath: string;
  startFromChunk: string;
  redoChunkIndex: string;
  overridesJson: string;
};

export type ChunkUiStatus = "pending" | "done" | "error";

export type RunStateSummary = {
  wavPath: string;
  totalChunks: number;
  doneChunks: number;
  errorChunks: number;
  pendingChunks: number;
  chunks: { index: number; status: ChunkUiStatus; error: string | null }[];
};

export type RunListItem = {
  runStatePath: string;
  wavPath: string;
  fileModifiedUnixMs: number;
  modelRepoId: string | null;
  modelRevision: string | null;
  language: string | null;
  returnTimestamps: boolean;
  totalChunks: number;
  doneChunks: number;
  pendingChunks: number;
  errorChunks: number;
};

function withFinalTxtExtension(runStatePath: string) {
  const trimmed = runStatePath.trim();
  if (!trimmed) return "";
  if (!trimmed.includes(".")) return `${trimmed}.final.txt`;
  return trimmed.replace(/\.[^./\\]+$/, ".final.txt");
}

function startArgsFromDraft(draft: TranscriptionConfigDraft): TranscriptionStartArgs | null {
  if (!draft.wavPath) return null;
  return {
    wav_path: draft.wavPath,
    model_repo_id: draft.modelRepoId.trim(),
    model_revision: trimToNull(draft.modelRevision),
    language: trimToNull(draft.language),
    return_timestamps: draft.returnTimestamps,
  };
}

export function useTranscription(
  appendUiError: (message: string) => void,
  opts: {
    defaults: {
      modelRepoId: string;
      modelRevision: string;
      language: string;
      returnTimestamps: boolean;
    };
    persistDefaults: (next: {
      modelRepoId: string;
      modelRevision: string;
      language: string;
      returnTimestamps: boolean;
    }) => Promise<void>;
  },
) {
  const safeInvoke = useSafeInvoke(appendUiError);
  const logs = useBackendLogs(appendUiError, {
    eventName: TRANSCRIPTION_EVENTS.log,
    getLogs: transcriptionGetLogs,
    clearLogs: transcriptionClearLogs,
  });

  const [state, setState] = useState<TranscriptionState | null>(null);
  const [progress, setProgress] = useState<TranscriptionProgress | null>(null);
  const [modelDownload, setModelDownload] = useState<ModelDownloadProgress | null>(null);
  const [runStatePath, setRunStatePath] = useState<string | null>(null);
  const [runSummary, setRunSummary] = useState<RunStateSummary | null>(null);
  const [liveChunks, setLiveChunks] = useState<TranscriptionChunkEvent[]>([]);
  const [runsQuery, setRunsQuery] = useState<string>("");
  const [runs, setRuns] = useState<RunListItem[]>([]);
  const [resumeRedo, setResumeRedo] = useState<ResumeRedoDraft>({
    runStatePath: "",
    startFromChunk: "",
    redoChunkIndex: "0",
    overridesJson: "{}",
  });
  const [resumeRedoError, setResumeRedoError] = useState<string | null>(null);

  const [draft, setDraft] = useState<TranscriptionConfigDraft>({
    wavPath: null,
    modelRepoId: opts.defaults.modelRepoId || DEFAULT_MODEL_REPO_ID,
    modelRevision: opts.defaults.modelRevision,
    language: opts.defaults.language,
    returnTimestamps: opts.defaults.returnTimestamps,
  });

  const userTouchedDefaultsRef = useRef(false);
  const lastAppliedDefaultsRef = useRef(opts.defaults);
  const lastSkippedCorruptedRunsRef = useRef<number>(0);

  useEffect(() => {
    const prev = lastAppliedDefaultsRef.current;
    const next = opts.defaults;
    lastAppliedDefaultsRef.current = next;

    if (userTouchedDefaultsRef.current) return;
    // Apply new defaults (e.g. after settings load) only if user hasn't touched them.
    if (
      prev.modelRepoId !== next.modelRepoId ||
      prev.modelRevision !== next.modelRevision ||
      prev.language !== next.language ||
      prev.returnTimestamps !== next.returnTimestamps
    ) {
      setDraft((p) => ({
        ...p,
        modelRepoId: next.modelRepoId || DEFAULT_MODEL_REPO_ID,
        modelRevision: next.modelRevision,
        language: next.language,
        returnTimestamps: next.returnTimestamps,
      }));
    }
  }, [opts.defaults]);

  useEffect(() => {
    // Persist transcription defaults implicitly (debounced) when user edits config fields.
    if (!userTouchedDefaultsRef.current) return;
    const t = setTimeout(() => {
      void opts.persistDefaults({
        modelRepoId: draft.modelRepoId,
        modelRevision: draft.modelRevision,
        language: draft.language,
        returnTimestamps: draft.returnTimestamps,
      });
    }, 400);
    return () => clearTimeout(t);
  }, [
    draft.language,
    draft.modelRepoId,
    draft.modelRevision,
    draft.returnTimestamps,
    opts.persistDefaults,
  ]);

  const computeRunStatePathForDraft = useCallback(async () => {
    const args = startArgsFromDraft(draft);
    if (!args) return null;
    const path = await safeInvoke("transcription_compute_run_state_path", () =>
      transcriptionComputeRunStatePath(args),
    );
    return path;
  }, [draft, safeInvoke]);

  const refreshState = useCallback(async () => {
    const s = await safeInvoke("transcription_get_state", transcriptionGetState);
    if (s) setState(s);
  }, [safeInvoke]);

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

    setRuns(
      response.items.map((it) => ({
        runStatePath: it.run_state_path,
        wavPath: it.wav_path,
        fileModifiedUnixMs: it.file_modified_unix_ms,
        modelRepoId: it.model_repo_id,
        modelRevision: it.model_revision,
        language: it.language,
        returnTimestamps: it.return_timestamps,
        totalChunks: it.total_chunks,
        doneChunks: it.done_chunks,
        pendingChunks: it.pending_chunks,
        errorChunks: it.error_chunks,
      })),
    );
  }, [runsQuery, safeInvoke]);

  const refreshRunSummary = useCallback(
    async (path: string | null) => {
      const p = (path ?? "").trim();
      if (!p) {
        setRunSummary(null);
        return;
      }
      try {
        const summary = await transcriptionGetRunStateSummary(p);
        setRunSummary({
          wavPath: summary.wav_path,
          totalChunks: summary.total_chunks,
          doneChunks: summary.done_chunks,
          errorChunks: summary.error_chunks,
          pendingChunks: summary.pending_chunks,
          chunks: summary.chunks.map((c) => ({
            index: c.index,
            status: c.status,
            error: c.error,
          })),
        });
      } catch {
        setRunSummary(null);
      }
    },
    [],
  );

  useTauriEvent<TranscriptionState>(TRANSCRIPTION_EVENTS.state, (s) => {
    setState(s);
    if (s.type === "Running") setProgress(s.progress);
    if (s.type === "Completed" || s.type === "Cancelled" || s.type === "Error") {
      setModelDownload(null);
    }
  });

  useTauriEvent<TranscriptionProgress>(TRANSCRIPTION_EVENTS.progress, setProgress);
  useTauriEvent<ModelDownloadProgress>(TRANSCRIPTION_EVENTS.modelDownload, setModelDownload);
  useTauriEvent<TranscriptionChunkEvent>(TRANSCRIPTION_EVENTS.chunk, (ev) => {
    setLiveChunks((prev) => {
      const next = prev.filter((c) => c.chunk_index !== ev.chunk_index);
      next.push(ev);
      next.sort((a, b) => a.chunk_index - b.chunk_index);
      if (next.length > LIVE_CHUNKS_LIMIT) {
        return next.slice(next.length - LIVE_CHUNKS_LIMIT);
      }
      return next;
    });
  });

  useEffect(() => {
    void refreshState();
  }, [refreshState]);

  useEffect(() => {
    const t = setTimeout(() => {
      void refreshRuns();
    }, 250);
    return () => clearTimeout(t);
  }, [refreshRuns, runsQuery]);

  useEffect(() => {
    void (async () => {
      const computed = await computeRunStatePathForDraft();
      if (computed) {
        setRunStatePath(computed);
        setResumeRedo((p) => ({ ...p, runStatePath: computed }));
        await refreshRunSummary(computed);
      } else {
        setRunStatePath(null);
        setRunSummary(null);
      }
    })();
  }, [computeRunStatePathForDraft, refreshRunSummary]);

  const isRunning = state?.type === "Running";
  const hasExistingRun = (runSummary?.totalChunks ?? 0) > 0;
  const canStart =
    !isRunning &&
    draft.wavPath != null &&
    draft.modelRepoId.trim().length > 0 &&
    !hasExistingRun;

  const chooseWav = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Choose WAV to transcribe",
      filters: [{ name: "WAV", extensions: ["wav"] }],
    });
    if (typeof selected !== "string") return;
    setDraft((p) => ({ ...p, wavPath: selected }));
  }, []);

  const chooseRunState = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Choose transcription run state",
      filters: [{ name: "Run state JSON", extensions: ["json"] }],
    });
    if (typeof selected !== "string") return;
    setResumeRedo((p) => ({ ...p, runStatePath: selected }));
  }, []);

  const start = useCallback(async () => {
    setLiveChunks([]);
    const args = startArgsFromDraft(draft);
    if (!args) return;
    const result = await safeInvoke("transcription_start", () =>
      transcriptionStart(args),
    );
    if (result) {
      setRunStatePath(result);
      setResumeRedo((p) => ({ ...p, runStatePath: result }));
      await refreshRunSummary(result);
      await refreshRuns();
    }
  }, [draft, refreshRunSummary, refreshRuns, safeInvoke]);

  const cancel = useCallback(async () => {
    await safeInvoke("transcription_cancel", transcriptionCancel);
  }, [safeInvoke]);

  const parseOverrides = useCallback((): unknown | null => {
    const raw = resumeRedo.overridesJson.trim();
    if (!raw) return {};
    try {
      const parsed = JSON.parse(raw);
      if (parsed == null) return {};
      if (typeof parsed !== "object" || Array.isArray(parsed)) {
        setResumeRedoError("Overrides must be a JSON object (e.g. {}).");
        return null;
      }
      return parsed;
    } catch {
      setResumeRedoError("Overrides is not valid JSON.");
      return null;
    }
  }, [resumeRedo.overridesJson]);

  const resume = useCallback(async () => {
    setLiveChunks([]);
    setResumeRedoError(null);
    const p = resumeRedo.runStatePath.trim();
    if (!p) {
      setResumeRedoError("Run state path is required.");
      return;
    }
    const overrides = parseOverrides();
    if (overrides == null) return;
    const startFromChunkRaw = resumeRedo.startFromChunk.trim();
    const startFromChunk =
      startFromChunkRaw.length === 0 ? null : Number.parseInt(startFromChunkRaw, 10);
    if (startFromChunkRaw.length > 0 && !Number.isFinite(startFromChunk)) {
      setResumeRedoError("Start from chunk must be a number.");
      return;
    }
    await safeInvoke("transcription_resume", () =>
      transcriptionResume({
        run_state_path: p,
        overrides,
        start_from_chunk: startFromChunkRaw.length === 0 ? null : (startFromChunk as number),
      }),
    );
    await refreshRunSummary(p);
    await refreshRuns();
  }, [
    parseOverrides,
    refreshRunSummary,
    refreshRuns,
    resumeRedo.runStatePath,
    resumeRedo.startFromChunk,
    safeInvoke,
  ]);

  const redoChunk = useCallback(async () => {
    setLiveChunks([]);
    setResumeRedoError(null);
    const p = resumeRedo.runStatePath.trim();
    if (!p) {
      setResumeRedoError("Run state path is required.");
      return;
    }
    const overrides = parseOverrides();
    if (overrides == null) return;
    const chunkIndex = Number.parseInt(resumeRedo.redoChunkIndex.trim(), 10);
    if (!Number.isFinite(chunkIndex)) {
      setResumeRedoError("Chunk index must be a number.");
      return;
    }
    await safeInvoke("transcription_redo_chunk", () =>
      transcriptionRedoChunk({
        run_state_path: p,
        chunk_index: chunkIndex,
        overrides,
      }),
    );
    await refreshRunSummary(p);
    await refreshRuns();
  }, [
    parseOverrides,
    refreshRunSummary,
    refreshRuns,
    resumeRedo.redoChunkIndex,
    resumeRedo.runStatePath,
    safeInvoke,
  ]);

  const selectRun = useCallback(
    async (p: string) => {
      setResumeRedo((prev) => ({ ...prev, runStatePath: p }));
      setRunStatePath(p);
      await refreshRunSummary(p);
    },
    [refreshRunSummary],
  );

  const deleteRun = useCallback(
    async (p: string) => {
      await safeInvoke("transcription_delete_run", () => transcriptionDeleteRun(p));
      if (runStatePath?.trim() === p.trim()) {
        setRunStatePath(null);
        setRunSummary(null);
        setResumeRedo((prev) => ({ ...prev, runStatePath: "" }));
      }
      await refreshRuns();
    },
    [refreshRuns, runStatePath, safeInvoke],
  );

  const cleanOldRuns = useCallback(async () => {
    await safeInvoke("transcription_clean_old_runs", () => transcriptionCleanOldRuns(RUNS_LIMIT));
    await refreshRuns();
  }, [refreshRuns, safeInvoke]);

  const openRunState = useCallback(async () => {
    const p = resumeRedo.runStatePath.trim() || runStatePath?.trim() || "";
    if (!p) return;
    await safeInvoke("opener.open_path", () => openPath(p));
  }, [resumeRedo.runStatePath, runStatePath, safeInvoke]);

  const openFinalTxt = useCallback(async () => {
    const p = resumeRedo.runStatePath.trim() || runStatePath?.trim() || "";
    if (!p) return;
    const finalPath = withFinalTxtExtension(p);
    await safeInvoke("opener.open_path", () => openPath(finalPath));
  }, [resumeRedo.runStatePath, runStatePath, safeInvoke]);

  const openRunsDir = useCallback(async () => {
    const p = await safeInvoke("transcription_get_runs_dir", transcriptionGetRunsDir);
    if (!p) return;
    await safeInvoke("opener.open_path", () => openPath(p));
  }, [safeInvoke]);

  const releaseResources = useCallback(async () => {
    await safeInvoke("transcription_release_resources", transcriptionReleaseResources);
  }, [safeInvoke]);

  const actions = useMemo(() => {
    return {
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
      setWavPath: (wavPath: string | null) => setDraft((p) => ({ ...p, wavPath })),
      setModelRepoId: (modelRepoId: string) => {
        userTouchedDefaultsRef.current = true;
        setDraft((p) => ({ ...p, modelRepoId }));
      },
      setModelRevision: (modelRevision: string) => {
        userTouchedDefaultsRef.current = true;
        setDraft((p) => ({ ...p, modelRevision }));
      },
      setLanguage: (language: string) => {
        userTouchedDefaultsRef.current = true;
        setDraft((p) => ({ ...p, language }));
      },
      setReturnTimestamps: (returnTimestamps: boolean) => {
        userTouchedDefaultsRef.current = true;
        setDraft((p) => ({ ...p, returnTimestamps }));
      },
      start,
      cancel,
      setRunStatePath,
      setResumeRedo,
      resume,
      redoChunk,
      openRunState,
      openFinalTxt,
      openRunsDir,
      releaseResources,
    };
  }, [
    cancel,
    chooseRunState,
    chooseWav,
    deleteRun,
    cleanOldRuns,
    logs.clearLogs,
    logs.loadLogs,
    openFinalTxt,
    openRunsDir,
    openRunState,
    redoChunk,
    refreshRuns,
    refreshState,
    releaseResources,
    resume,
    selectRun,
    start,
  ]);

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
    hasExistingRun,
    resumeRedo,
    resumeRedoError,
    finalTxtPath: withFinalTxtExtension(runStatePath ?? ""),
    actions,
  };
}
