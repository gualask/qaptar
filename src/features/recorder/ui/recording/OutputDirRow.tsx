import { ExternalLink, FolderOpen, Settings2, X } from "lucide-react";

import { Button } from "@/shared/ui/Button";
import { Panel } from "@/shared/ui/Panel";

export function OutputDirRow(props: {
  outputDir: string;
  effectiveOutputDir: string;
  outputDirResolveError: string;
  onChooseOutputDir: () => void;
  onClearOutputDir: () => void;
  onOpenOutputDir: () => void;
}) {
  const shown = props.outputDirResolveError
    ? `Error: ${props.outputDirResolveError}`
    : props.effectiveOutputDir.trim() !== ""
      ? props.effectiveOutputDir
      : "(resolving…)";

  const selected = props.outputDir.trim() === "" ? "(default)" : props.outputDir;

  return (
    <Panel className="px-4 py-2.5">
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-slate-800 text-slate-400 border border-slate-700">
            <FolderOpen className="h-4 w-4" />
          </div>
          <div className="min-w-0">
            <div className="truncate font-mono text-xs text-slate-300">{shown}</div>
            <div className="truncate text-[10px] text-slate-500">Selected: {selected}</div>
          </div>
        </div>

        <div className="flex shrink-0 gap-2">
          <Button type="button" variant="secondary" size="sm" onClick={props.onChooseOutputDir}>
            <Settings2 className="h-4 w-4" />
            Change
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            onClick={props.onOpenOutputDir}
            disabled={!!props.outputDirResolveError}
          >
            <ExternalLink className="h-4 w-4" />
            Open
          </Button>
          <Button type="button" variant="ghost" size="sm" onClick={props.onClearOutputDir}>
            <X className="h-4 w-4" />
            Reset
          </Button>
        </div>
      </div>
    </Panel>
  );
}
