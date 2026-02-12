import { useMemo, useState } from "react";
import {
  Copy,
  ExternalLink,
  FileAudio,
  FileText,
  Folder,
  Play,
  RefreshCw,
  RotateCcw,
  Settings2,
  Square,
  Trash2,
} from "lucide-react";

import { cx } from "@/shared/cx";
import { Button } from "@/shared/ui/Button";
import { ConfirmDialog } from "@/shared/ui/ConfirmDialog";
import { LogsPanel } from "@/shared/ui/LogsPanel";
import { Panel } from "@/shared/ui/Panel";
import type {
  LogEntry,
  RecordingState,
  TranscriptionChunkEvent,
  TranscriptionProgress,
  TranscriptionState,
} from "@/types";

function statusLabel(state: TranscriptionState | null) {
  if (!state) return { label: "Loading…", color: "text-slate-400" };
  switch (state.type) {
    case "Idle":
      return { label: "Idle", color: "text-slate-400" };
    case "Running":
      if (state.cancel_requested) return { label: "Cancelling…", color: "text-amber-300" };
      return { label: "Running", color: "text-emerald-400" };
    case "Completed":
      return { label: "Completed", color: "text-emerald-400" };
    case "Cancelled":
      return { label: "Cancelled", color: "text-slate-400" };
    case "Error":
      return { label: "Error", color: "text-rose-400" };
  }
}

function effectiveProgress(state: TranscriptionState | null, progress: TranscriptionProgress | null) {
  if (state?.type === "Running") return progress ?? state.progress;
  return null;
}

export type TranscriptionMainData = {
  state: TranscriptionState | null;
  progress: TranscriptionProgress | null;
  runStatePath: string | null;
  finalTxtPath: string | null;
  recordingState: RecordingState | null;
  logs: LogEntry[];
  canStart: boolean;
  hasExistingRun: boolean;
  selectedWavPath: string | null;
  liveChunks: TranscriptionChunkEvent[];
  runSummary: {
    totalChunks: number;
    doneChunks: number;
    errorChunks: number;
    pendingChunks: number;
    chunks: { index: number; status: "pending" | "done" | "error"; error: string | null }[];
  } | null;
  runsQuery: string;
  runs: {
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
  }[];
  resumeRedo: {
    runStatePath: string;
    startFromChunk: string;
    redoChunkIndex: string;
    overridesJson: string;
  };
  resumeRedoError: string | null;
};

export type TranscriptionMainActions = {
  onStart: () => void;
  onCancel: () => void;
  onChooseInputWav: () => void;
  onClearInputWav: () => void;
  onStopRecording: () => void;
  onCopyRunStatePath: () => void;
  onOpenRunState: () => void;
  onOpenFinalTxt: () => void;
  onOpenRunsDir: () => void;
  onReleaseResources: () => void;
  onChooseRunState: () => void;
  onClearLogs: () => void;
  onChangeResumeRedo: (next: TranscriptionMainData["resumeRedo"]) => void;
  onResume: () => void;
  onRedoChunk: () => void;
  onChangeRunsQuery: (next: string) => void;
  onRefreshRuns: () => void;
  onSelectRun: (runStatePath: string) => void;
  onDeleteRun: (runStatePath: string) => void;
  onCleanOldRuns: () => void;
};

type ConfirmState =
  | { kind: "none" }
  | { kind: "clean-old-runs" }
  | { kind: "delete-run"; runStatePath: string; wavPath: string };

function basename(p: string) {
  const s = p.replace(/\\/g, "/");
  const parts = s.split("/");
  return parts[parts.length - 1] || p;
}

function chunkPreview(text: string) {
  const t = (text ?? "").trim();
  if (!t) return "(empty)";
  const oneLine = t.replace(/\s+/g, " ");
  return oneLine.length > 240 ? `${oneLine.slice(0, 240)}…` : oneLine;
}

function formatModifiedTime(unixMs: number) {
  const date = new Date(unixMs);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString();
}

function currentRunInputPath(state: TranscriptionState | null): string | null {
  if (!state) return null;
  switch (state.type) {
    case "Running":
    case "Completed":
    case "Cancelled":
      return state.wav_path;
    case "Error":
      return state.wav_path;
    case "Idle":
      return null;
  }
}

export function TranscriptionMain(props: {
  data: TranscriptionMainData;
  actions: TranscriptionMainActions;
}) {
  const [confirmState, setConfirmState] = useState<ConfirmState>({ kind: "none" });

  const status = useMemo(() => statusLabel(props.data.state), [props.data.state]);
  const progress = useMemo(
    () => effectiveProgress(props.data.state, props.data.progress),
    [props.data.progress, props.data.state],
  );
  const isRunning = props.data.state?.type === "Running";
  const cancelRequested = props.data.state?.type === "Running" && props.data.state.cancel_requested;
  const hasSelectedRun = props.data.resumeRedo.runStatePath.trim().length > 0;

  const recordingBusy =
    props.data.recordingState?.type === "Recording" || props.data.recordingState?.type === "Starting";

  const selectedInputPath = props.data.selectedWavPath?.trim() ?? "";
  const runInputPath = useMemo(() => currentRunInputPath(props.data.state), [props.data.state]);

  const headerHint = useMemo(() => {
    if (isRunning) {
      return "Transcription is running. Monitor progress, live preview, and logs below.";
    }
    if (props.data.canStart) {
      return "Ready. Press Start to transcribe the selected WAV.";
    }
    return "Choose an input WAV below to start a new run.";
  }, [isRunning, props.data.canStart]);

  const closeConfirmDialog = () => setConfirmState({ kind: "none" });

  const onConfirmDialog = () => {
    if (confirmState.kind === "clean-old-runs") {
      props.actions.onCleanOldRuns();
      closeConfirmDialog();
      return;
    }
    if (confirmState.kind === "delete-run") {
      props.actions.onDeleteRun(confirmState.runStatePath);
      closeConfirmDialog();
    }
  };

  return (
    <div className="flex-1 min-h-0 overflow-hidden flex flex-col">
      <header className="p-6 pb-3 shrink-0">
        <div className="flex items-center justify-between gap-6 mb-4">
          <div>
            <h2 className="text-xl font-bold mb-1 flex items-center gap-2">
              <FileText className="h-5 w-5 text-emerald-400" />
              Transcription
            </h2>
            <div className="flex items-center gap-2 text-sm text-slate-500">
              <span
                className={cx(
                  "inline-block w-2 h-2 rounded-full shadow-[0_0_10px_rgba(16,185,129,0.9)]",
                  isRunning ? "bg-emerald-400 animate-pulse" : "bg-slate-600",
                )}
              />
              Status: <span className={status.color}>{status.label}</span>
            </div>
            <div className="mt-1 text-xs text-slate-600">{headerHint}</div>
          </div>

          <div className="flex flex-col items-end gap-2">
            <Button
              type="button"
              variant={isRunning ? "danger" : "primary"}
              size="lg"
              onClick={isRunning ? props.actions.onCancel : props.actions.onStart}
              disabled={(isRunning && cancelRequested) || (!isRunning && !props.data.canStart)}
            >
              {isRunning ? <Square className="h-4 w-4" /> : <Play className="h-4 w-4" />}
              {isRunning ? (cancelRequested ? "Cancelling…" : "Cancel") : "Start"}
            </Button>
            {!isRunning && !props.data.canStart ? (
              <div className="text-[11px] text-slate-500">Select an input WAV to start a new run.</div>
            ) : null}
          </div>
        </div>

        <Panel className="px-4 py-2.5">
          <div className="flex items-center justify-between gap-3">
            <div className="flex min-w-0 items-center gap-3">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-slate-800 text-slate-400 border border-slate-700">
                <FileAudio className="h-4 w-4" />
              </div>
              <div className="min-w-0">
                <div className="truncate font-mono text-xs text-slate-300">
                  {selectedInputPath || "(no file selected)"}
                </div>
                {runInputPath && runInputPath !== selectedInputPath ? (
                  <div className="truncate text-[10px] text-slate-500">Current run: {runInputPath}</div>
                ) : (
                  <div className="truncate text-[10px] text-slate-500">Input WAV</div>
                )}
              </div>
            </div>

            <div className="flex shrink-0 gap-2">
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={props.actions.onChooseInputWav}
                disabled={isRunning}
              >
                <Settings2 className="h-4 w-4" />
                Change
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={props.actions.onClearInputWav}
                disabled={isRunning || selectedInputPath.length === 0}
              >
                Clear
              </Button>
            </div>
          </div>
        </Panel>

        {recordingBusy ? (
          <div className="mt-4 rounded-2xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 flex items-center justify-between gap-4">
            <div className="min-w-0">
              <div className="text-sm font-semibold text-amber-200">Recording in progress</div>
              <div className="text-xs text-amber-200/70">
                Stop recording if you want maximum CPU for transcription.
              </div>
            </div>
            <Button type="button" size="sm" variant="secondary" onClick={props.actions.onStopRecording}>
              Stop recording
            </Button>
          </div>
        ) : null}
      </header>

      <div className="px-6 pb-6 flex-1 min-h-0 flex flex-col gap-4 overflow-hidden">
        <div className="flex-1 min-h-0 overflow-y-auto pr-1">
          {progress ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="flex items-center justify-between gap-3 mb-2">
                <div className="text-sm font-semibold text-slate-200">Progress</div>
                <div className="text-xs font-mono tabular-nums text-slate-500">
                  {progress.done_chunks}/{progress.total_chunks} ({progress.percent}%)
                </div>
              </div>
              <div className="h-2 rounded-full bg-slate-800 overflow-hidden">
                <div className="h-full bg-emerald-500" style={{ width: `${progress.percent}%` }} />
              </div>
            </div>
          ) : null}

          {props.data.liveChunks.length > 0 ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="flex items-center justify-between gap-3 mb-2">
                <div className="text-sm font-semibold text-slate-200">Live preview</div>
                <div className="text-xs text-slate-500">
                  {props.data.liveChunks.length} chunk{props.data.liveChunks.length === 1 ? "" : "s"}
                </div>
              </div>
              <Panel variant="deep" className="p-3">
                <div className="max-h-56 overflow-y-auto space-y-2 text-xs">
                  {props.data.liveChunks.map((c) => (
                    <div key={c.chunk_index} className="rounded-xl border border-slate-800 bg-slate-950/40 p-2">
                      <div className="font-mono text-[10px] text-slate-500">
                        chunk {c.chunk_index} • {String(c.status).toUpperCase()}
                      </div>
                      {String(c.status) === "error" ? (
                        <div className="mt-1 text-rose-200/80 break-words">{c.error ?? "(error)"}</div>
                      ) : (
                        <div className="mt-1 text-slate-200 break-words">{chunkPreview(c.text)}</div>
                      )}
                    </div>
                  ))}
                </div>
              </Panel>
            </div>
          ) : null}

          {props.data.state?.type === "Completed" ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="text-sm font-semibold text-slate-200 mb-2">Transcript</div>
              <pre className="whitespace-pre-wrap text-sm text-slate-200 leading-relaxed">
                {props.data.state.transcript.text}
              </pre>
            </div>
          ) : null}

          {props.data.state?.type === "Error" ? (
            <div className="rounded-2xl border border-rose-500/30 bg-rose-500/10 p-4 mb-5">
              <div className="text-sm font-semibold text-rose-200 mb-1">Transcription error</div>
              <div className="text-xs text-rose-200/70 break-words">{props.data.state.message}</div>
            </div>
          ) : null}

          <details className="rounded-2xl border border-slate-800 bg-slate-950/30 mb-5">
            <summary className="cursor-pointer select-none px-4 py-3">
              <div className="text-sm font-semibold text-slate-200">Advanced tools</div>
              <div className="text-xs text-slate-500 mt-1">
                Run selection, recovery, and maintenance.
              </div>
            </summary>

            <div className="px-4 pb-4 space-y-5 border-t border-slate-800/80 pt-4">
              <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4">
                <div className="text-sm font-semibold text-slate-200">Selected run</div>
                {props.data.runStatePath ? (
                  <>
                    <div className="mt-2 text-xs text-slate-500 break-words">
                      File: <span className="text-slate-300">{props.data.runStatePath}</span>
                    </div>
                    {props.data.runSummary ? (
                      <div className="mt-2 text-xs text-slate-500">
                        Progress:{" "}
                        <span className="text-slate-300 font-mono tabular-nums">
                          {props.data.runSummary.doneChunks}/{props.data.runSummary.totalChunks}
                        </span>
                        {" · "}
                        Pending:{" "}
                        <span className="text-amber-200 font-mono tabular-nums">
                          {props.data.runSummary.pendingChunks}
                        </span>
                        {" · "}
                        Errors:{" "}
                        <span className="text-rose-200 font-mono tabular-nums">
                          {props.data.runSummary.errorChunks}
                        </span>
                      </div>
                    ) : null}
                  </>
                ) : (
                  <div className="mt-2 text-xs text-slate-500">
                    No run selected yet. Select one from Recent runs.
                  </div>
                )}

                <div className="mt-3 flex flex-wrap items-center gap-2">
                  <Button type="button" size="sm" variant="secondary" onClick={props.actions.onOpenRunsDir}>
                    <Folder className="h-4 w-4" />
                    Open runs folder
                  </Button>
                  <Button type="button" size="sm" variant="secondary" onClick={props.actions.onReleaseResources}>
                    Release model memory
                  </Button>
                </div>
              </div>

              <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4">
                <div className="flex items-center justify-between gap-3 mb-3">
                  <div className="text-sm font-semibold text-slate-200">Recent runs</div>
                  <div className="flex items-center gap-2">
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={props.actions.onRefreshRuns}
                      title="Refresh runs"
                    >
                      <RefreshCw className="h-4 w-4" />
                      Refresh
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={() => setConfirmState({ kind: "clean-old-runs" })}
                      disabled={isRunning}
                      title="Delete old runs and keep the 8 most recent"
                    >
                      <Trash2 className="h-4 w-4" />
                      Clean old
                    </Button>
                  </div>
                </div>

                <div className="space-y-3">
                  <input
                    value={props.data.runsQuery}
                    onChange={(e) => props.actions.onChangeRunsQuery(e.currentTarget.value)}
                    placeholder="Search by WAV path or model…"
                    className={cx(
                      "block w-full pl-4 pr-4 py-2 rounded-xl text-sm",
                      "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
                      "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
                    )}
                  />

                  {props.data.runs.length === 0 ? (
                    <div className="text-xs text-slate-500">
                      {props.data.runsQuery.trim()
                        ? "No runs match this search. Try a different query or clear the filter."
                        : "No runs found. Start a transcription from an input WAV."}
                    </div>
                  ) : (
                    <div className="space-y-2">
                      {props.data.runs.slice(0, 8).map((r) => {
                        const isActive = props.data.runStatePath?.trim() === r.runStatePath.trim();
                        const label = basename(r.wavPath);
                        const progressLabel = `${r.doneChunks}/${r.totalChunks}`;
                        const color =
                          r.errorChunks > 0
                            ? "text-rose-200 bg-rose-500/10 border-rose-500/20"
                            : r.pendingChunks > 0
                              ? "text-amber-200 bg-amber-500/10 border-amber-500/20"
                              : "text-emerald-200 bg-emerald-500/10 border-emerald-500/20";
                        const meta: string[] = [];
                        if (r.language) meta.push(`Language: ${r.language}`);
                        if (r.returnTimestamps) meta.push("Timestamps: on");
                        if (r.modelRepoId) meta.push(`Model: ${basename(r.modelRepoId)}`);

                        return (
                          <div
                            key={r.runStatePath}
                            className={cx(
                              "rounded-xl border border-slate-800 bg-slate-950/30 px-3 py-2 flex items-center justify-between gap-3",
                              isActive && "ring-1 ring-emerald-500/40",
                            )}
                          >
                            <div className="min-w-0">
                              <div className="text-sm font-semibold text-slate-200 truncate">{label}</div>
                              <div className="text-xs text-slate-600 truncate">{r.wavPath}</div>
                              <div className="mt-1 text-[10px] text-slate-600 truncate">
                                Updated: {formatModifiedTime(r.fileModifiedUnixMs)}
                              </div>
                              {meta.length > 0 ? (
                                <div className="mt-1 text-[10px] text-slate-600 truncate">{meta.join(" · ")}</div>
                              ) : null}
                            </div>

                            <div className="flex items-center gap-2 shrink-0">
                              <div className={cx("text-[10px] font-mono tabular-nums px-2 py-1 rounded-lg border", color)}>
                                {progressLabel}
                              </div>
                              <Button
                                type="button"
                                size="sm"
                                variant={isActive ? "secondary" : "ghost"}
                                onClick={() => props.actions.onSelectRun(r.runStatePath)}
                                disabled={isRunning}
                                title={isActive ? "Run selected" : "Select run"}
                              >
                                <Folder className="h-4 w-4" />
                                {isActive ? "Selected" : "Select"}
                              </Button>
                              <Button
                                type="button"
                                size="sm"
                                variant="ghost"
                                onClick={() =>
                                  setConfirmState({
                                    kind: "delete-run",
                                    runStatePath: r.runStatePath,
                                    wavPath: r.wavPath,
                                  })
                                }
                                disabled={isRunning}
                                title="Delete run"
                              >
                                <Trash2 className="h-4 w-4" />
                                Delete
                              </Button>
                            </div>
                          </div>
                        );
                      })}
                      {props.data.runs.length > 8 ? (
                        <div className="text-[10px] text-slate-600">Showing first 8 runs.</div>
                      ) : null}
                    </div>
                  )}
                </div>
              </div>

              <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4">
                <div className="text-sm font-semibold text-slate-200 mb-3">Run recovery</div>

                <div className="space-y-3">
                  {props.data.runSummary ? (
                    <div className="rounded-xl border border-slate-800 bg-slate-950/30 p-3">
                      <div className="flex items-center justify-between gap-3">
                        <div className="text-xs font-semibold text-slate-200">Chunks</div>
                        <div className="text-[10px] font-mono tabular-nums text-slate-500">
                          {props.data.runSummary.doneChunks}/{props.data.runSummary.totalChunks} done ·{" "}
                          {props.data.runSummary.pendingChunks} pending · {props.data.runSummary.errorChunks} error
                        </div>
                      </div>
                      <div className="mt-3 grid grid-cols-6 gap-2">
                        {props.data.runSummary.chunks.slice(0, 24).map((c) => (
                          <button
                            key={c.index}
                            type="button"
                            disabled={isRunning || (c.status !== "done" && c.status !== "error")}
                            onClick={() =>
                              props.actions.onChangeResumeRedo({
                                ...props.data.resumeRedo,
                                redoChunkIndex: String(c.index),
                              })
                            }
                            className={cx(
                              "px-2 py-1 rounded-lg text-[10px] font-mono tabular-nums border transition",
                              c.status === "done"
                                ? "border-emerald-500/20 bg-emerald-500/10 text-emerald-200 hover:bg-emerald-500/15"
                                : c.status === "error"
                                  ? "border-rose-500/20 bg-rose-500/10 text-rose-200 hover:bg-rose-500/15"
                                  : "border-slate-800 bg-slate-900/30 text-slate-500 cursor-default",
                              isRunning && "opacity-60 cursor-not-allowed",
                            )}
                            title={c.error ?? undefined}
                          >
                            {c.index}
                          </button>
                        ))}
                      </div>
                      {props.data.runSummary.totalChunks > 24 ? (
                        <div className="mt-2 text-[10px] text-slate-600">Showing first 24 chunks.</div>
                      ) : null}
                    </div>
                  ) : (
                    <div className="text-xs text-slate-500">
                      {hasSelectedRun
                        ? "Selected run details are unavailable. Try selecting the run again."
                        : "No run selected. Select a run in Recent runs to enable recovery actions."}
                    </div>
                  )}

                  {props.data.resumeRedoError ? (
                    <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
                      {props.data.resumeRedoError}
                    </div>
                  ) : null}

                  <div className="grid grid-cols-2 gap-3">
                    <div className="rounded-xl border border-slate-800 bg-slate-950/30 p-3">
                      <div className="text-xs font-semibold text-slate-200 mb-2">Resume</div>
                      <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        onClick={props.actions.onResume}
                        disabled={isRunning || !hasSelectedRun}
                      >
                        <RotateCcw className="h-4 w-4" />
                        Resume pending
                      </Button>
                    </div>

                    <div className="rounded-xl border border-slate-800 bg-slate-950/30 p-3">
                      <div className="text-xs font-semibold text-slate-200 mb-2">Redo chunk</div>
                      <div className="flex items-center gap-2 mb-3">
                        <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                          Chunk index
                        </div>
                        <input
                          value={props.data.resumeRedo.redoChunkIndex}
                          onChange={(e) =>
                            props.actions.onChangeResumeRedo({
                              ...props.data.resumeRedo,
                              redoChunkIndex: e.currentTarget.value,
                            })
                          }
                          disabled={isRunning || !hasSelectedRun}
                          className={cx(
                            "ml-auto w-24 px-3 py-2 rounded-xl text-xs font-mono tabular-nums",
                            "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
                            "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
                          )}
                        />
                      </div>
                      <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        onClick={props.actions.onRedoChunk}
                        disabled={isRunning || !hasSelectedRun}
                      >
                        Redo
                      </Button>
                    </div>
                  </div>

                  {!hasSelectedRun ? (
                    <div className="text-xs text-slate-500">
                      Select a run in Recent runs (or choose one manually) to enable Resume and Redo.
                    </div>
                  ) : null}

                  <div className="rounded-xl border border-slate-800 bg-slate-950/20 p-3">
                    <div className="text-xs font-semibold text-slate-300">Run options</div>
                    <div className="mt-3 space-y-3">
                      <div className="flex items-center gap-2">
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          onClick={props.actions.onChooseRunState}
                          disabled={isRunning}
                        >
                          Choose run…
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          onClick={props.actions.onOpenRunState}
                          disabled={isRunning}
                          title="Open run state JSON"
                        >
                          <ExternalLink className="h-4 w-4" />
                          Open
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          onClick={props.actions.onCopyRunStatePath}
                          disabled={!props.data.runStatePath}
                          title="Copy run state path"
                        >
                          <Copy className="h-4 w-4" />
                          Copy
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          disabled={props.data.state?.type !== "Completed"}
                          onClick={props.actions.onOpenFinalTxt}
                          title="Open final transcript file"
                        >
                          <ExternalLink className="h-4 w-4" />
                          TXT
                        </Button>
                      </div>

                      <div>
                        <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600 mb-1">
                          Start from chunk (resume)
                        </div>
                        <input
                          value={props.data.resumeRedo.startFromChunk}
                          onChange={(e) =>
                            props.actions.onChangeResumeRedo({
                              ...props.data.resumeRedo,
                              startFromChunk: e.currentTarget.value,
                            })
                          }
                          placeholder="(empty)"
                          className={cx(
                            "block w-40 px-3 py-2 rounded-xl text-xs font-mono tabular-nums",
                            "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
                            "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
                          )}
                        />
                      </div>

                      <div>
                        <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600 mb-1">
                          Overrides (JSON object)
                        </div>
                        <textarea
                          value={props.data.resumeRedo.overridesJson}
                          onChange={(e) =>
                            props.actions.onChangeResumeRedo({
                              ...props.data.resumeRedo,
                              overridesJson: e.currentTarget.value,
                            })
                          }
                          rows={4}
                          className={cx(
                            "block w-full px-3 py-2 rounded-xl text-xs font-mono",
                            "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
                            "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
                          )}
                        />
                        <div className="mt-1 text-[10px] text-slate-600">
                          Example: {"{ \"vad_enabled\": true, \"vad_threshold\": 0.55 }"}
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </details>
        </div>

        <div className="shrink-0">
          <LogsPanel
            title="System Trace"
            logs={props.data.logs}
            onClear={props.actions.onClearLogs}
            heightClassName="h-36"
          />
        </div>
      </div>

      <ConfirmDialog
        open={confirmState.kind !== "none"}
        title={confirmState.kind === "clean-old-runs" ? "Clean old runs?" : "Delete selected run?"}
        description={
          confirmState.kind === "clean-old-runs"
            ? "This keeps the 8 most recent runs and deletes the rest."
            : "This deletes the run-state JSON and final transcript file, if present."
        }
        details={
          confirmState.kind === "delete-run" ? <div className="break-words">{confirmState.wavPath}</div> : undefined
        }
        cancelLabel="Cancel"
        confirmLabel={confirmState.kind === "clean-old-runs" ? "Clean old" : "Delete run"}
        confirmVariant="danger"
        onConfirm={onConfirmDialog}
        onCancel={closeConfirmDialog}
      />
    </div>
  );
}
