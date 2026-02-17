import { useCallback, useEffect, useRef, useState } from "react";
import { X } from "lucide-react";

import type { LogEntry } from "@/types";
import { Button } from "@/shared/ui/Button";
import { Panel } from "@/shared/ui/Panel";

function levelClass(level: string) {
  const v = level.toLowerCase();
  if (v === "error") return "text-rose-300";
  if (v === "warn" || v === "warning") return "text-amber-200";
  if (v === "info") return "text-slate-300";
  return "text-slate-300";
}

export function LogsPanel(props: {
  title?: string;
  logs: LogEntry[];
  onClear?: () => void;
  heightClassName?: string;
}) {
  const title = props.title ?? "Logs";
  const elRef = useRef<HTMLDivElement | null>(null);
  const [pinned, setPinned] = useState(true);

  useEffect(() => {
    const el = elRef.current;
    if (!el) return;
    if (!pinned) return;
    el.scrollTop = el.scrollHeight;
  }, [props.logs, pinned]);

  const onScroll = useCallback((e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    const threshold = 24;
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight <= threshold;
    setPinned(atBottom);
  }, []);

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-xs font-bold uppercase tracking-[0.2em] text-slate-500">{title}</h3>
        {props.onClear ? (
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={props.onClear}
            disabled={props.logs.length === 0}
          >
            <X className="h-4 w-4" />
            Clear
          </Button>
        ) : null}
      </div>

      <Panel className="p-4" variant="solid">
        <div
          ref={elRef}
          onScroll={onScroll}
          className={[
            props.heightClassName ?? "h-44",
            "overflow-y-auto font-mono text-xs text-slate-300",
          ].join(" ")}
        >
          {props.logs.length === 0 ? (
            <div className="text-slate-600">No logs yet.</div>
          ) : (
            props.logs.map((l, idx) => {
              const t = new Date(l.ts_ms).toLocaleTimeString();
              const level = String(l.level);
              return (
                <div key={`${l.ts_ms}-${idx}`} className="whitespace-pre-wrap">
                  <span className="text-slate-500">[{t}] </span>
                  <span className={levelClass(level)}>{level.toUpperCase()}</span>
                  <span className="text-slate-500">: </span>
                  <span>{l.message}</span>
                  {l.path ? <span className="text-slate-500"> ({l.path})</span> : null}
                </div>
              );
            })
          )}
        </div>
      </Panel>
    </div>
  );
}
