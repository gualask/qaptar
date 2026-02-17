import { ArrowDown } from "lucide-react";

import { Button } from "@/shared/ui/Button";
import { Panel } from "@/shared/ui/Panel";
import type { TranscriptionChunkEvent } from "@/types";
import { useLivePreviewAutoFollow } from "./useLivePreviewAutoFollow";

function chunkPreview(status: TranscriptionChunkEvent["status"], text: string) {
  const s = String(status ?? "");
  const t = (text ?? "").trim();
  if (!t) {
    if (s === "pending") return "…";
    if (s === "done") return "Silence/noise";
    return "(empty)";
  }
  const oneLine = t.replace(/\s+/g, " ");
  return oneLine.length > 240 ? `${oneLine.slice(0, 240)}…` : oneLine;
}

export function LivePreviewPanel(props: { chunks: TranscriptionChunkEvent[] }) {
  const { autoFollow, scrollerRef, onScroll, jumpToLatest } = useLivePreviewAutoFollow({
    itemCount: props.chunks.length,
  });

  if (props.chunks.length === 0) return null;

  return (
    <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-4 mb-5">
      <div className="flex items-center justify-between gap-3 mb-2">
        <div className="text-sm font-semibold text-slate-200">Live preview</div>
        <div className="flex items-center gap-2">
          <div className="text-xs text-slate-500">
            {props.chunks.length} chunk{props.chunks.length === 1 ? "" : "s"} ·{" "}
            {autoFollow ? "Following latest" : "Manual scroll"}
          </div>
          {!autoFollow ? (
            <Button type="button" size="sm" variant="ghost" onClick={jumpToLatest}>
              <ArrowDown className="h-4 w-4" />
              Jump to latest
            </Button>
          ) : null}
        </div>
      </div>
      <Panel variant="deep" className="p-3">
        <div ref={scrollerRef} onScroll={onScroll} className="max-h-56 overflow-y-auto space-y-2 text-xs">
          {props.chunks.map((c) => (
            <div key={c.chunk_index} className="rounded-xl border border-slate-800 bg-slate-950/40 p-2">
              <div className="font-mono text-[10px] text-slate-500">
                chunk {c.chunk_index} • {String(c.status).toUpperCase()}
              </div>
              {String(c.status) === "error" ? (
                <div className="mt-1 text-slate-400 break-words">Failed</div>
              ) : (
                <div className="mt-1 text-slate-200 break-words">{chunkPreview(c.status, c.text)}</div>
              )}
            </div>
          ))}
        </div>
      </Panel>
    </div>
  );
}
