import { useMemo } from "react";
import { FileText, Square, Play, Copy, RotateCcw, ExternalLink, Trash2, RefreshCw, Folder } from "lucide-react";

import { cx } from "@/shared/cx";
import { Button } from "@/shared/ui/Button";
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

export function TranscriptionMain(props: {
  data: TranscriptionMainData;
  actions: TranscriptionMainActions;
}) {
  const status = useMemo(() => statusLabel(props.data.state), [props.data.state]);
  const progress = useMemo(
    () => effectiveProgress(props.data.state, props.data.progress),
    [props.data.progress, props.data.state],
  );
  const isRunning = props.data.state?.type === "Running";
  const cancelRequested = props.data.state?.type === "Running" && props.data.state.cancel_requested;

  const recordingBusy =
    props.data.recordingState?.type === "Recording" || props.data.recordingState?.type === "Starting";

  const inputLabel = useMemo(() => {
    if (props.data.state?.type === "Running") return props.data.state.wav_path;
    if (props.data.state?.type === "Completed") return props.data.state.wav_path;
    if (props.data.state?.type === "Cancelled") return props.data.state.wav_path;
    if (props.data.state?.type === "Error") return props.data.state.wav_path ?? props.data.selectedWavPath;
    return props.data.selectedWavPath;
  }, [props.data.selectedWavPath, props.data.state]);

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
            {inputLabel ? (
              <div className="mt-1 text-xs text-slate-500 break-words">
                Input: <span className="text-slate-300">{inputLabel}</span>
              </div>
            ) : (
              <div className="mt-1 text-xs text-slate-600">Input: (none selected)</div>
            )}
          </div>

          <div className="flex gap-3">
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
          </div>
        </div>

        {recordingBusy ? (
          <div className="rounded-2xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 flex items-center justify-between gap-4">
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
          {props.data.hasExistingRun && !isRunning ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="text-sm font-semibold text-slate-200 mb-1">Existing run found</div>
              <div className="text-xs text-slate-500">
                Resume pending chunks or redo a specific chunk. Start is disabled to avoid overwriting progress.
              </div>
            </div>
          ) : null}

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

          {props.data.runStatePath ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="flex items-center justify-between gap-3 mb-2">
                <div className="text-sm font-semibold text-slate-200">Run state</div>
                <div className="flex items-center gap-2">
                  {/* Advanced / dev-only actions live in the Resume/Redo panel to reduce clutter. */}
                </div>
              </div>
              <div className="text-xs text-slate-500">
                Run state is managed internally. Use Resume/Redo actions below.
              </div>
              <div className="mt-2 text-xs text-slate-500 break-words">
                Path: <span className="text-slate-300">{props.data.runStatePath}</span>
              </div>
              <div className="mt-3 flex flex-wrap items-center gap-2">
                <Button type="button" size="sm" variant="secondary" onClick={props.actions.onOpenRunsDir}>
                  <Folder className="h-4 w-4" />
                  Runs folder
                </Button>
                <Button type="button" size="sm" variant="secondary" onClick={props.actions.onReleaseResources}>
                  Release memory
                </Button>
              </div>
            </div>
          ) : null}

          {props.data.liveChunks.length > 0 ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="flex items-center justify-between gap-3 mb-2">
                <div className="text-sm font-semibold text-slate-200">Live output</div>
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

        <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
          <div className="flex items-center justify-between gap-3 mb-3">
            <div className="text-sm font-semibold text-slate-200">Runs</div>
            <div className="flex items-center gap-2">
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={() => {
                  if (!confirm("Delete all but the 8 most recent runs?")) return;
                  props.actions.onCleanOldRuns();
                }}
                disabled={isRunning}
                title="Delete old runs (keep 8)"
              >
                <Trash2 className="h-4 w-4" />
              </Button>
              <Button type="button" size="sm" variant="ghost" onClick={props.actions.onRefreshRuns} title="Refresh">
                <RefreshCw className="h-4 w-4" />
              </Button>
            </div>
          </div>

          <div className="space-y-3">
            <div className="relative">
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
            </div>

            {props.data.runs.length === 0 ? (
              <div className="text-xs text-slate-500">No runs found.</div>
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
                  if (r.language) meta.push(`lang:${r.language}`);
                  if (r.returnTimestamps) meta.push("ts:on");
                  if (r.modelRepoId) meta.push(basename(r.modelRepoId));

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
                        {meta.length > 0 ? (
                          <div className="mt-1 text-[10px] text-slate-600 truncate">
                            {meta.join(" · ")}
                          </div>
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
                          title="Load run"
                        >
                          <Folder className="h-4 w-4" />
                        </Button>
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          onClick={() => {
                            if (!confirm(`Delete run for:\n${r.wavPath}\n\nThis deletes the run-state JSON and final.txt (if any).`)) {
                              return;
                            }
                            props.actions.onDeleteRun(r.runStatePath);
                          }}
                          disabled={isRunning}
                          title="Delete run"
                        >
                          <Trash2 className="h-4 w-4" />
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

        <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
          <div className="flex items-center justify-between gap-3 mb-3">
            <div className="text-sm font-semibold text-slate-200">Resume / Redo</div>
            <div className="flex items-center gap-2">
              {/* Advanced run-state actions are in the details panel below. */}
            </div>
          </div>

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
                No run state loaded yet. Start a transcription or choose an existing run.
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
                <Button type="button" size="sm" variant="secondary" onClick={props.actions.onResume} disabled={isRunning}>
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
                    className={cx(
                      "ml-auto w-24 px-3 py-2 rounded-xl text-xs font-mono tabular-nums",
                      "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
                      "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
                    )}
                  />
                </div>
                <Button type="button" size="sm" variant="secondary" onClick={props.actions.onRedoChunk} disabled={isRunning}>
                  Redo
                </Button>
              </div>
            </div>

            <details className="rounded-xl border border-slate-800 bg-slate-950/20 p-3">
              <summary className="text-xs font-semibold text-slate-300 cursor-pointer select-none">
                Advanced
              </summary>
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
            </details>
          </div>
        </div>

        {props.data.state?.type === "Completed" ? (
          <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4">
            <div className="text-sm font-semibold text-slate-200 mb-2">Transcript</div>
            <pre className="whitespace-pre-wrap text-sm text-slate-200 leading-relaxed">
              {props.data.state.transcript.text}
            </pre>
          </div>
        ) : null}

        {props.data.state?.type === "Error" ? (
          <div className="rounded-2xl border border-rose-500/30 bg-rose-500/10 p-4">
            <div className="text-sm font-semibold text-rose-200 mb-1">Transcription error</div>
            <div className="text-xs text-rose-200/70 break-words">{props.data.state.message}</div>
          </div>
        ) : null}
        </div>

        <div className="shrink-0">
          <LogsPanel
            title="Activity"
            logs={props.data.logs}
            onClear={props.actions.onClearLogs}
            heightClassName="h-36"
          />
        </div>
      </div>
    </div>
  );
}
