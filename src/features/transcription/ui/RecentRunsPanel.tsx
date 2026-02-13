import { Folder, RefreshCw, Trash2 } from "lucide-react";

import type { RunListItem } from "@/features/transcription/model/transcriptionTypes";
import { cx } from "@/shared/cx";
import { Button } from "@/shared/ui/Button";

type RecentRunsPanelProps = {
  runsQuery: string;
  runs: RunListItem[];
  selectedRunStatePath: string | null;
  isRunning: boolean;
  onChangeRunsQuery: (next: string) => void;
  onRefreshRuns: () => void;
  onRequestCleanOldRuns: () => void;
  onSelectRun: (runStatePath: string) => void;
  onRequestDeleteRun: (runStatePath: string, wavPath: string) => void;
};

function basename(p: string) {
  const s = p.replace(/\\/g, "/");
  const parts = s.split("/");
  return parts[parts.length - 1] || p;
}

function formatModifiedTime(unixMs: number) {
  const date = new Date(unixMs);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString();
}

export function RecentRunsPanel(props: RecentRunsPanelProps) {
  return (
    <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4">
      <div className="flex items-center justify-between gap-3 mb-3">
        <div className="text-sm font-semibold text-slate-200">Recent runs</div>
        <div className="flex items-center gap-2">
          <Button type="button" size="sm" variant="ghost" onClick={props.onRefreshRuns} title="Refresh runs">
            <RefreshCw className="h-4 w-4" />
            Refresh
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={props.onRequestCleanOldRuns}
            disabled={props.isRunning}
            title="Delete old runs and keep the 8 most recent"
          >
            <Trash2 className="h-4 w-4" />
            Clean old
          </Button>
        </div>
      </div>

      <div className="space-y-3">
        <input
          value={props.runsQuery}
          onChange={(e) => props.onChangeRunsQuery(e.currentTarget.value)}
          placeholder="Search by WAV path or model…"
          className={cx(
            "block w-full pl-4 pr-4 py-2 rounded-xl text-sm",
            "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
            "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
          )}
        />

        {props.runs.length === 0 ? (
          <div className="text-xs text-slate-500">
            {props.runsQuery.trim()
              ? "No runs match this search. Try a different query or clear the filter."
              : "No runs found. Start a transcription from an input WAV."}
          </div>
        ) : (
          <div className="space-y-2">
            {props.runs.slice(0, 8).map((r) => {
              const isActive = props.selectedRunStatePath?.trim() === r.runStatePath.trim();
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
                      onClick={() => props.onSelectRun(r.runStatePath)}
                      disabled={props.isRunning}
                      title={isActive ? "Run selected" : "Select run"}
                    >
                      <Folder className="h-4 w-4" />
                      {isActive ? "Selected" : "Select"}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={() => props.onRequestDeleteRun(r.runStatePath, r.wavPath)}
                      disabled={props.isRunning}
                      title="Delete run"
                    >
                      <Trash2 className="h-4 w-4" />
                      Delete
                    </Button>
                  </div>
                </div>
              );
            })}
            {props.runs.length > 8 ? <div className="text-[10px] text-slate-600">Showing first 8 runs.</div> : null}
          </div>
        )}
      </div>
    </div>
  );
}
