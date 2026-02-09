import { AlertTriangle } from "lucide-react";

import { Button } from "@/shared/ui/Button";
import { Panel } from "@/shared/ui/Panel";

export function ResetSettingsConfirmModal(props: {
  open: boolean;
  resetting: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  if (!props.open) return null;

  return (
    <div className="absolute inset-0 z-50 flex items-center justify-center p-6 bg-black/60">
      <Panel variant="solid" className="w-full max-w-md p-5">
        <div className="flex items-start gap-3">
          <div className="mt-0.5 h-9 w-9 rounded-xl bg-amber-500/20 text-amber-200 flex items-center justify-center">
            <AlertTriangle className="h-5 w-5" />
          </div>
          <div className="min-w-0">
            <div className="text-base font-bold text-slate-100">Reset settings to defaults?</div>
            <div className="mt-1 text-sm text-slate-400">
              This resets recorder and transcription settings in config.json. This action cannot be
              undone.
            </div>
          </div>
        </div>

        <div className="mt-4 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2 text-xs text-slate-300">
          Output directory, capture mode, gains, device selection, and transcription defaults will
          be restored.
        </div>

        <div className="mt-5 flex items-center justify-end gap-2">
          <Button type="button" variant="secondary" onClick={props.onCancel} disabled={props.resetting}>
            Keep settings
          </Button>
          <Button type="button" variant="danger" onClick={props.onConfirm} disabled={props.resetting}>
            {props.resetting ? "Resetting…" : "Reset now"}
          </Button>
        </div>
      </Panel>
    </div>
  );
}
