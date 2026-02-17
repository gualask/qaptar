import { useMemo, useState } from "react";
import {
  FileAudio,
  FolderPlus,
  FolderOpen,
  Play,
  RefreshCw,
  RotateCcw,
  Settings2,
  Square,
  Trash2,
  X,
} from "lucide-react";

import { cx } from "@/shared/cx";
import { Button } from "@/shared/ui/Button";
import { ConfirmDialog } from "@/shared/ui/ConfirmDialog";
import { DropdownSelect } from "@/shared/ui/DropdownSelect";
import { LogsPanel } from "@/shared/ui/LogsPanel";
import { Panel } from "@/shared/ui/Panel";
import type { RunListItem } from "@/features/transcription/model/transcriptionTypes";
import type {
  LogEntry,
  RecordingState,
  TranscriptionChunkEvent,
  TranscriptionProgress,
  TranscriptionState,
} from "@/types";
import { LivePreviewPanel } from "./LivePreviewPanel";

const NONE_RUN_ID = "__none__";

function effectiveProgress(state: TranscriptionState | null, progress: TranscriptionProgress | null) {
  if (state?.type === "Running") return progress ?? state.progress;
  return null;
}

export type TranscriptionMainData = {
  state: TranscriptionState | null;
  progress: TranscriptionProgress | null;
  runStatePath: string | null;
  recordingState: RecordingState | null;
  logs: LogEntry[];
  canStart: boolean;
  selectedWavPath: string | null;
  liveChunks: TranscriptionChunkEvent[];
  runSummary: {
    totalChunks: number;
    doneChunks: number;
    errorChunks: number;
    pendingChunks: number;
    chunks: { index: number; status: "pending" | "done" | "error"; error: string | null }[];
  } | null;
  runs: RunListItem[];
  resumeRedo: {
    runStatePath: string;
    redoChunkIndex: string;
  };
  resumeRedoError: string | null;
};

export type TranscriptionMainActions = {
  onStart: () => void;
  onCancel: () => void;
  onChooseInputWav: () => void;
  onClearInputWav: () => void;
  onStopRecording: () => void;
  onClearSelectedRun: () => void;
  onOpenOutputDir: () => void;
  onChooseRunState: () => void;
  onClearLogs: () => void;
  onChangeResumeRedo: (next: TranscriptionMainData["resumeRedo"]) => void;
  onResume: () => void;
  onRedoChunk: () => void;
  onRefreshRuns: () => void;
  onSelectRun: (runStatePath: string) => void;
  onDeleteRun: (runStatePath: string) => void;
};

type ConfirmState =
  | { kind: "none" }
  | { kind: "delete-run"; runStatePath: string; wavPath: string };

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
  const [chunkFilter, setChunkFilter] = useState<"all" | "pending" | "done" | "error">("all");
  const [advancedOpen, setAdvancedOpen] = useState<boolean>(false);

  const progress = useMemo(
    () => effectiveProgress(props.data.state, props.data.progress),
    [props.data.progress, props.data.state],
  );
  const isRunning = props.data.state?.type === "Running";
  const hasTranscriptionError = props.data.state?.type === "Error";
  const transcriptionErrorMessage =
    props.data.state?.type === "Error" ? props.data.state.message : null;
  const cancelRequested = props.data.state?.type === "Running" && props.data.state.cancel_requested;
  const selectedRunStatePath = (props.data.runStatePath ?? "").trim();
  const hasSelectedRun = selectedRunStatePath.length > 0;
  const selectedRedoIndex = useMemo(() => {
    const raw = props.data.resumeRedo.redoChunkIndex.trim();
    if (!raw) return null;
    const parsed = Number.parseInt(raw, 10);
    if (!Number.isFinite(parsed)) return null;
    return parsed;
  }, [props.data.resumeRedo.redoChunkIndex]);

  const visibleChunks = useMemo(() => {
    const chunks = props.data.runSummary?.chunks ?? [];
    if (chunkFilter === "all") return chunks;
    return chunks.filter((c) => c.status === chunkFilter);
  }, [chunkFilter, props.data.runSummary]);

  const recordingBusy =
    props.data.recordingState?.type === "Recording" || props.data.recordingState?.type === "Starting";

  const selectedInputPath = props.data.selectedWavPath?.trim() ?? "";
  const runInputPath = useMemo(() => currentRunInputPath(props.data.state), [props.data.state]);

  const closeConfirmDialog = () => setConfirmState({ kind: "none" });

  const onConfirmDialog = () => {
    if (confirmState.kind === "delete-run") {
      props.actions.onDeleteRun(confirmState.runStatePath);
      closeConfirmDialog();
    }
  };

  const selectRunFromUi = (runStatePath: string) => {
    props.actions.onSelectRun(runStatePath);
  };

  const runOptions = useMemo(() => {
    const toName = (path: string) => {
      const parts = path.replace(/\\/g, "/").split("/");
      return parts[parts.length - 1] || path;
    };
    return props.data.runs.map((r) => {
      const wavName = r.wavPath.replace(/\\/g, "/").split("/").pop() || r.wavPath;
      const status = `${r.doneChunks}/${r.totalChunks}`;
      return {
        id: r.runStatePath,
        label: `${wavName} (${status})`,
        sublabel: toName(r.runStatePath),
      };
    });
  }, [props.data.runs]);

  return (
    <div className="flex-1 min-h-0 overflow-hidden flex flex-col">
      <header className="p-5 pb-2 shrink-0">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0 flex-1">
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
                    <div className="truncate text-[10px] text-slate-600">
                      Output files are saved next to this WAV file.
                    </div>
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
                    <X className="h-4 w-4" />
                    Clear
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={props.actions.onOpenOutputDir}
                    disabled={!hasSelectedRun && selectedInputPath.length === 0}
                    title="Open output WAV folder"
                  >
                    <FolderOpen className="h-4 w-4" />
                    Output Folder
                  </Button>
                </div>
              </div>
            </Panel>
          </div>

          <div className="shrink-0 flex flex-col items-end gap-2 pt-1">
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

        <Panel className="px-4 py-2.5 mt-2">
          <div className="min-w-0">
            <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
              Selected run
            </div>
            <div className="mt-1 flex flex-wrap items-center gap-2">
              <div className="min-w-[260px] max-w-[520px] flex-1">
                <DropdownSelect
                  placeholder="(none)"
                  disabled={isRunning}
                  searchable={false}
                  items={[
                    { id: NONE_RUN_ID, label: "(none)", sublabel: "No run selected" },
                    ...runOptions,
                  ]}
                  valueId={props.data.runStatePath?.trim() || NONE_RUN_ID}
                  onChange={(nextId) => {
                    if (nextId === NONE_RUN_ID) {
                      props.actions.onClearSelectedRun();
                      return;
                    }
                    selectRunFromUi(nextId);
                  }}
                  onOpen={props.actions.onRefreshRuns}
                />
              </div>
              <Button
                type="button"
                size="icon"
                variant="ghost"
                onClick={props.actions.onRefreshRuns}
                title="Refresh runs"
              >
                <RefreshCw className="h-4 w-4" />
              </Button>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={props.actions.onChooseRunState}
                disabled={isRunning}
                title="Import run state JSON"
              >
                <FolderPlus className="h-4 w-4" />
                Import
              </Button>
            </div>
            {props.data.runStatePath ? (
              <div className="mt-1 text-[10px] text-slate-600 break-words">
                {props.data.runStatePath}
              </div>
            ) : (
              <div className="mt-1 text-[10px] text-slate-600">
                Pick a previous run to resume/redo. This also loads its WAV into Input.
              </div>
            )}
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
              <Square className="h-4 w-4" />
              Stop recording
            </Button>
          </div>
        ) : null}
      </header>

      <div className="px-5 pb-5 flex-1 min-h-0 flex flex-col gap-3 overflow-hidden">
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

          <LivePreviewPanel chunks={props.data.liveChunks} />

          {props.data.state?.type === "Completed" ? (
            <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
              <div className="text-sm font-semibold text-slate-200 mb-2">Transcript</div>
              <pre className="whitespace-pre-wrap text-sm text-slate-200 leading-relaxed">
                {props.data.state.transcript.text}
              </pre>
            </div>
          ) : null}

          {hasTranscriptionError ? (
            <div className="rounded-2xl border border-rose-500/30 bg-rose-500/10 p-4 mb-5">
              <div className="text-sm font-semibold text-rose-200 mb-1">Transcription error</div>
              <div className="text-xs text-rose-200/70 break-words">{transcriptionErrorMessage}</div>
            </div>
          ) : null}

          <details
            className="rounded-2xl border border-slate-800 bg-slate-950/30 mb-5"
            open={advancedOpen}
            onToggle={(e) => setAdvancedOpen((e.currentTarget as HTMLDetailsElement).open)}
          >
            <summary className="cursor-pointer select-none px-4 py-3">
              <div className="text-sm font-semibold text-slate-200">Advanced tools</div>
              <div className="text-xs text-slate-500 mt-1">
                Recovery and maintenance.
              </div>
            </summary>

            <div className="px-4 pb-4 space-y-5 border-t border-slate-800/80 pt-4">
              <div className="flex items-start justify-between gap-4">
                  <div className="min-w-0 text-xs text-slate-500">
                    Resume processes pending chunks. For redo, click a chunk below to select it.
                  </div>
                  <div className="shrink-0 flex items-center gap-2">
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      onClick={props.actions.onResume}
                      disabled={isRunning || !hasSelectedRun}
                      title="Resume pending chunks"
                    >
                      <RotateCcw className="h-4 w-4" />
                      Resume
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      onClick={props.actions.onRedoChunk}
                      disabled={isRunning || !hasSelectedRun || selectedRedoIndex === null}
                      title="Redo selected chunk"
                    >
                      <RefreshCw className="h-4 w-4" />
                      Redo
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="danger"
                      onClick={() =>
                        setConfirmState({
                          kind: "delete-run",
                          runStatePath: selectedRunStatePath,
                          wavPath: selectedRunStatePath,
                        })
                      }
                      disabled={isRunning || !hasSelectedRun}
                      title="Delete selected run"
                    >
                      <Trash2 className="h-4 w-4" />
                      Delete
                    </Button>
                  </div>
                </div>

              {!props.data.runSummary ? (
                <div className="text-xs text-slate-500">
                  {hasSelectedRun
                    ? "Selected run details are unavailable. Try selecting the run again."
                    : "No run selected. Use Selected run above to enable recovery actions."}
                </div>
              ) : (
                <div className="rounded-xl border border-slate-800 bg-slate-950/30 p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="text-xs font-semibold text-slate-200">Chunks</div>
                    <div className="text-[10px] font-mono tabular-nums text-slate-500">
                      {props.data.runSummary.doneChunks}/{props.data.runSummary.totalChunks} done ·{" "}
                      {props.data.runSummary.pendingChunks} pending · {props.data.runSummary.errorChunks} error
                    </div>
                  </div>

                  <div className="mt-3 flex items-center gap-2">
                    {(["all", "error", "pending", "done"] as const).map((k) => (
                      <button
                        key={k}
                        type="button"
                        disabled={isRunning}
                        onClick={() => setChunkFilter(k)}
                        className={cx(
                          "px-2 py-1 rounded-lg text-[10px] font-black uppercase tracking-[0.12em] border",
                          chunkFilter === k
                            ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
                            : "border-slate-800 bg-slate-900/30 text-slate-500 hover:bg-slate-900/40",
                          isRunning && "opacity-60 cursor-not-allowed",
                        )}
                      >
                        {k}
                      </button>
                    ))}
                  </div>

                  <div className="mt-3 max-h-44 overflow-auto pr-1">
                    <div className="flex flex-wrap gap-2">
                      {visibleChunks.map((c) => (
                        <button
                          key={c.index}
                          type="button"
                          disabled={isRunning || !hasSelectedRun}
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
                                : "border-amber-500/20 bg-amber-500/10 text-amber-200 hover:bg-amber-500/15",
                            selectedRedoIndex === c.index && "ring-2 ring-emerald-400/60",
                            isRunning && "opacity-60 cursor-not-allowed",
                          )}
                          title={c.error ?? undefined}
                        >
                          {c.index}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              )}

              {props.data.resumeRedoError ? (
                <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
                  {props.data.resumeRedoError}
                </div>
              ) : null}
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
        title="Delete selected run?"
        description="This deletes the run-state JSON and final transcript file, if present."
        details={
          confirmState.kind === "delete-run" ? <div className="break-words">{confirmState.wavPath}</div> : undefined
        }
        cancelLabel="Cancel"
        confirmLabel="Delete run"
        confirmVariant="danger"
        onConfirm={onConfirmDialog}
        onCancel={closeConfirmDialog}
      />
    </div>
  );
}
