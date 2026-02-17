import { useMemo } from "react";
import { RotateCcw, Trash2 } from "lucide-react";

import { cx } from "@/shared/cx";
import { Button } from "@/shared/ui/Button";
import { DropdownSelect } from "@/shared/ui/DropdownSelect";
import { Section } from "@/shared/ui/Section";
import type { ModelDownloadProgress } from "@/types";
import type { SupportedTranscriptionModel } from "@/features/transcription/model/transcriptionTypes";
import { useModelDownloadStats } from "./useModelDownloadStats";
import { NumberSettingField } from "./NumberSettingField";

export type TranscriptionSidebarData = {
  supportedModels: SupportedTranscriptionModel[];
  modelRepoId: string;
  modelRevision: string;
  language: string;
  returnTimestamps: boolean;
  persistAsDefaults: boolean;
  cpuThreads: number;
  chunkLenS: number;
  overlapS: number;
  parakeetTdt: {
    skipLowLevelEnabled: boolean;
    skipLowLevelRmsThreshold: number;
    skipLowLevelPeakAbsThreshold: number;
    dropPunctOnly: boolean;
    encoderBackend: "auto" | "cpu_only";
  };
  modelDownload: ModelDownloadProgress | null;
  isRunning: boolean;
};

export type TranscriptionSidebarActions = {
  onSelectModel: (next: { repoId: string; revision: string }) => void;
  onChangeLanguage: (next: string) => void;
  onChangeReturnTimestamps: (next: boolean) => void;
  onChangePersistAsDefaults: (next: boolean) => void;
  onReleaseResources: () => void;
  onCleanOldRuns: () => void;
  onChangeCpuThreads: (next: number) => void;
  onChangeChunkLenS: (next: number) => void;
  onChangeOverlapS: (next: number) => void;
  onChangeParakeetTdt: (patch: Partial<TranscriptionSidebarData["parakeetTdt"]>) => void;
};

export function TranscriptionSidebarContent(props: {
  data: TranscriptionSidebarData;
  actions: TranscriptionSidebarActions;
}) {
  const selectedModel = useMemo(
    () =>
      props.data.supportedModels.find(
        (model) =>
          model.repoId === props.data.modelRepoId.trim() &&
          model.revision === props.data.modelRevision.trim(),
      ) ?? null,
    [props.data.modelRepoId, props.data.modelRevision, props.data.supportedModels],
  );
  const items = useMemo(
    () =>
      props.data.supportedModels.map((model) => ({
        id: model.id,
        label: model.label,
        sublabel: `${model.sublabel} — ${model.repoId}`,
        searchText: `${model.label} ${model.repoId}`,
      })),
    [props.data.supportedModels],
  );
  const downloadStats = useModelDownloadStats(props.data.modelDownload);
  const isParakeet = selectedModel?.kind === "parakeet_tdt";
  const cpuChoices = useMemo(() => {
    const max = typeof navigator !== "undefined" ? navigator.hardwareConcurrency ?? 8 : 8;
    const n = Math.max(1, Math.min(64, max));
    const values = [0, ...Array.from({ length: n }, (_, i) => i + 1)];
    return values;
  }, []);
  const cpuChoiceItems = useMemo(
    () =>
      cpuChoices.map((v) => ({
        id: String(v),
        label: v === 0 ? "Auto" : `${v}`,
      })),
    [cpuChoices],
  );
  const encoderBackendItems = useMemo(
    () => [
      { id: "auto", label: "Auto", sublabel: "DirectML if available" },
      { id: "cpu_only", label: "CPU only" },
    ],
    [],
  );

  return (
    <div className="space-y-5">
      <Section title="Model">
        <div className="space-y-3">
          {props.data.supportedModels.length === 0 ? (
            <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
              No supported transcription models were returned by the backend.
            </div>
          ) : null}

          <DropdownSelect
            placeholder="Select model…"
            items={items}
            valueId={selectedModel?.id ?? null}
            disabled={props.data.supportedModels.length === 0}
            searchable={false}
            onChange={(nextId) => {
              const selected = props.data.supportedModels.find((model) => model.id === nextId);
              if (!selected) return;
              props.actions.onSelectModel({
                repoId: selected.repoId,
                revision: selected.revision,
              });
            }}
          />

          {props.data.modelDownload ? (
            <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
              <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                Downloading model files
              </div>
              <div className="mt-1 flex items-center justify-between gap-2">
                <div className="text-xs text-slate-300 truncate">{props.data.modelDownload.filename}</div>
                <div className="text-[10px] font-mono tabular-nums text-slate-500">
                  {props.data.modelDownload.percent}%
                </div>
              </div>
              <div className="mt-2 h-2 rounded-full bg-slate-800 overflow-hidden">
                <div
                  className="h-full bg-emerald-500"
                  style={{ width: `${props.data.modelDownload.percent}%` }}
                />
              </div>
              {downloadStats ? (
                <div className="mt-2 grid grid-cols-3 gap-2 text-[10px] text-slate-500">
                  <div className="truncate">Size: {downloadStats.downloadedLabel}</div>
                  <div className="truncate">Speed: {downloadStats.speedLabel}</div>
                  <div className="truncate">ETA: {downloadStats.etaLabel}</div>
                </div>
              ) : null}
              <div className="mt-1 text-[10px] text-slate-500">
                Download happens once, then files are reused from cache.
              </div>
            </div>
          ) : null}

          <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
            <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
              Effective model
            </div>
            {selectedModel ? (
              <div className="mt-1 text-xs text-slate-300 break-words">
                {selectedModel.repoId}
                {selectedModel.revision ? <span className="text-slate-500">@{selectedModel.revision}</span> : null}
              </div>
            ) : (
              <div className="mt-1 text-xs text-slate-500">
                No supported model selected.
              </div>
            )}
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                Language (optional)
              </div>
              <div className="text-xs text-slate-500">e.g. en, it, fr</div>
            </div>
            <input
              value={props.data.language}
              onChange={(e) => props.actions.onChangeLanguage(e.currentTarget.value)}
              placeholder="auto"
              className={cx(
                "w-24 px-3 py-2 rounded-xl text-xs",
                "bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600",
                "focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none",
              )}
            />
          </div>

          <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
            <div className="min-w-0">
              <div className="text-xs font-semibold text-slate-200">Timestamps</div>
              <div className="text-xs text-slate-500">Enable segment timestamps (slower).</div>
            </div>
            <input
              type="checkbox"
              checked={props.data.returnTimestamps}
              onChange={(e) => props.actions.onChangeReturnTimestamps(e.currentTarget.checked)}
              className="h-4 w-4 accent-emerald-400"
            />
          </label>

          <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
            <div className="min-w-0">
              <div className="text-xs font-semibold text-slate-200">Persist As Defaults</div>
              <div className="text-xs text-slate-500">
                When off, these settings apply only to the next run.
              </div>
            </div>
            <input
              type="checkbox"
              checked={props.data.persistAsDefaults}
              onChange={(e) => props.actions.onChangePersistAsDefaults(e.currentTarget.checked)}
              className="h-4 w-4 accent-emerald-400"
            />
          </label>

          <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={props.actions.onReleaseResources}
              className="w-full"
            >
              <RotateCcw className="h-4 w-4" />
              Release model memory
            </Button>
          </div>

        </div>
      </Section>

      <Section title="Performance">
        <div className="space-y-3">
          <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
            <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
              CPU threads
            </div>
            <div className="mt-1 text-xs text-slate-500">
              Auto uses ORT defaults. Lower values keep the system responsive.
            </div>
            <div className="mt-2">
              <DropdownSelect
                searchable={false}
                items={cpuChoiceItems}
                valueId={String(props.data.cpuThreads)}
                onChange={(nextId) => {
                  const parsed = Number.parseInt(nextId, 10);
                  props.actions.onChangeCpuThreads(Number.isFinite(parsed) ? parsed : 0);
                }}
              />
            </div>
          </div>
        </div>
      </Section>

      <Section title="Chunking">
        <div className="space-y-3">
          <NumberSettingField
            mode="inline"
            label="Chunk length (s)"
            description="Larger is faster but uses more memory."
            tooltip="Allowed range: 5 to 120 seconds."
            value={props.data.chunkLenS}
            min={5}
            max={120}
            step={1}
            onChange={props.actions.onChangeChunkLenS}
          />

          <NumberSettingField
            mode="inline"
            label="Overlap (s)"
            description="Helps avoid cut words (slower)."
            tooltip="Allowed range: 0 to 30 seconds, step 0.5."
            value={props.data.overlapS}
            min={0}
            max={30}
            step={0.5}
            onChange={props.actions.onChangeOverlapS}
          />
        </div>
      </Section>

      {isParakeet ? (
        <Section title="Parakeet TDT Tuning">
          <div className="space-y-3">
            <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-slate-200">Skip low-level audio</div>
                <div className="text-xs text-slate-500">Treat near-silence/noise as empty.</div>
              </div>
              <input
                type="checkbox"
                checked={props.data.parakeetTdt.skipLowLevelEnabled}
                onChange={(e) =>
                  props.actions.onChangeParakeetTdt({ skipLowLevelEnabled: e.currentTarget.checked })
                }
                className="h-4 w-4 accent-emerald-400"
              />
            </label>

            <div className="grid grid-cols-2 gap-2">
              <NumberSettingField
                mode="stacked"
                label="RMS threshold"
                labelClassName="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600"
                tooltip="Allowed range: 0.000 to 0.200, step 0.001."
                value={props.data.parakeetTdt.skipLowLevelRmsThreshold}
                min={0}
                max={0.2}
                step={0.001}
                onChange={(next) =>
                  props.actions.onChangeParakeetTdt({
                    skipLowLevelRmsThreshold: next,
                  })
                }
              />

              <NumberSettingField
                mode="stacked"
                label="Peak abs threshold"
                labelClassName="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600"
                tooltip="Allowed range: 0.000 to 1.000, step 0.005."
                value={props.data.parakeetTdt.skipLowLevelPeakAbsThreshold}
                min={0}
                max={1}
                step={0.005}
                onChange={(next) =>
                  props.actions.onChangeParakeetTdt({
                    skipLowLevelPeakAbsThreshold: next,
                  })
                }
              />
            </div>

            <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-slate-200">Drop punctuation-only output</div>
                <div className="text-xs text-slate-500">Avoid outputs like “.” on noise.</div>
              </div>
              <input
                type="checkbox"
                checked={props.data.parakeetTdt.dropPunctOnly}
                onChange={(e) =>
                  props.actions.onChangeParakeetTdt({ dropPunctOnly: e.currentTarget.checked })
                }
                className="h-4 w-4 accent-emerald-400"
              />
            </label>

            <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
              <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                Encoder backend
              </div>
              <div className="mt-1">
                <DropdownSelect
                  searchable={false}
                  items={encoderBackendItems}
                  valueId={props.data.parakeetTdt.encoderBackend}
                  onChange={(nextId) =>
                    props.actions.onChangeParakeetTdt({
                      encoderBackend: nextId === "cpu_only" ? "cpu_only" : "auto",
                    })
                  }
                />
              </div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2 text-xs text-slate-500">
              Note: Parakeet TDT ignores explicit language hints; language is auto-detected.
            </div>
          </div>
        </Section>
      ) : null}

      <Section title="Maintenance">
        <div className="space-y-3">
          <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
            <div className="text-xs text-slate-500 mb-2">
              Keep only the 8 most recent runs.
            </div>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => {
                if (!window.confirm("Delete old runs and keep only the 8 most recent?")) return;
                props.actions.onCleanOldRuns();
              }}
              disabled={props.data.isRunning}
              className="w-full"
            >
              <Trash2 className="h-4 w-4" />
              Clean Old Runs
            </Button>
          </div>
        </div>
      </Section>
    </div>
  );
}
