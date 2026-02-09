import { Play, Square } from "lucide-react";

import type {
  RecorderScreenActions,
  RecorderScreenData,
  RecorderScreenSettings,
} from "@/features/recorder/ui/RecorderScreen";
import { Button } from "@/shared/ui/Button";
import { OutputDirRow } from "@/features/recorder/ui/recording/OutputDirRow";
import { useRecorderWorkspaceHeaderModel } from "@/features/recorder/model/useRecorderWorkspaceHeaderModel";

export function RecorderWorkspaceHeader(props: {
  settings: RecorderScreenSettings;
  data: RecorderScreenData;
  actions: RecorderScreenActions;
}) {
  const model = useRecorderWorkspaceHeaderModel(props);

  return (
    <header className="p-6 pb-3">
      <div className="flex items-center justify-between gap-6 mb-4">
        <div>
          <h2 className="text-xl font-bold mb-1">Central Workspace</h2>
          <div className="flex items-center gap-2 text-sm text-slate-500">
            <span className="inline-block w-2 h-2 rounded-full bg-emerald-400 shadow-[0_0_10px_rgba(16,185,129,0.9)] animate-pulse" />
            Status: <span className={model.status.color}>{model.status.label}</span>
          </div>
        </div>

        <div className="flex items-center gap-6">
          <div className="flex flex-col items-end">
            <div className="text-[10px] font-bold uppercase tracking-[0.15em] text-slate-500">
              Session Timer
            </div>
            <div className="font-mono text-xl font-bold tabular-nums">
              {model.timerLabel}
            </div>
          </div>

          <div className="flex gap-3">
            <Button
              type="button"
              variant={model.primaryVariant}
              size="lg"
              onClick={model.onPrimaryClick}
              disabled={model.startDisabled}
            >
              {model.isBusy ? <Square className="h-4 w-4" /> : <Play className="h-4 w-4" />}
              {model.primaryLabel}
            </Button>
          </div>
        </div>
      </div>

      <OutputDirRow {...model.outputDirRowProps} />
    </header>
  );
}
