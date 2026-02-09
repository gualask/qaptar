import { useMemo } from "react";
import { AlertTriangle } from "lucide-react";

import { Panel } from "@/shared/ui/Panel";
import { Button } from "@/shared/ui/Button";

export function QuitConfirmModal(props: {
  open: boolean;
  busy: {
    recording: boolean;
    transcription: boolean;
  };
  quitting: boolean;
  onCancelAndQuit: () => void;
  onKeepRunning: () => void;
}) {
  const busyLines = useMemo(() => {
    const out: string[] = [];
    if (props.busy.recording) out.push("Recording is in progress — qaptar will finalize the WAV before quitting.");
    if (props.busy.transcription) out.push("Transcription is running — you can resume later from the saved run.");
    return out;
  }, [props.busy.recording, props.busy.transcription]);

  if (!props.open) return null;

  return (
    <div className="absolute inset-0 z-50 flex items-center justify-center p-6 bg-black/60">
      <Panel variant="solid" className="w-full max-w-md p-5">
        <div className="flex items-start gap-3">
          <div className="mt-0.5 h-9 w-9 rounded-xl bg-amber-500/20 text-amber-200 flex items-center justify-center">
            <AlertTriangle className="h-5 w-5" />
          </div>
          <div className="min-w-0">
            <div className="text-base font-bold text-slate-100">Quit qaptar?</div>
            {props.quitting ? (
              <div className="mt-1 text-sm text-slate-400">
                Cancelling… qaptar will quit when it’s safe.
              </div>
            ) : (
              <div className="mt-1 text-sm text-slate-400">
                qaptar is busy. You can cancel the current operation and quit, or keep it running in the tray.
              </div>
            )}
          </div>
        </div>

        {busyLines.length > 0 ? (
          <div className="mt-4 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2 text-xs text-slate-300 space-y-1">
            {busyLines.map((l) => (
              <div key={l}>• {l}</div>
            ))}
          </div>
        ) : null}

        <div className="mt-5 flex items-center justify-end gap-2">
          <Button type="button" variant="secondary" onClick={props.onKeepRunning}>
            Keep running
          </Button>
          <Button
            type="button"
            variant="danger"
            onClick={props.onCancelAndQuit}
            disabled={props.quitting}
          >
            {props.quitting ? "Cancelling…" : "Cancel & quit"}
          </Button>
        </div>
      </Panel>
    </div>
  );
}
