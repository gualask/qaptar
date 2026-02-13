import { useMemo } from "react";

import { cx } from "@/shared/cx";
import { DropdownSelect } from "@/shared/ui/DropdownSelect";
import { Section } from "@/shared/ui/Section";
import type { ModelDownloadProgress } from "@/types";
import type { SupportedTranscriptionModel } from "@/features/transcription/model/transcriptionTypes";

export type TranscriptionSidebarData = {
  supportedModels: SupportedTranscriptionModel[];
  modelRepoId: string;
  modelRevision: string;
  language: string;
  returnTimestamps: boolean;
  modelDownload: ModelDownloadProgress | null;
};

export type TranscriptionSidebarActions = {
  onSelectModel: (next: { repoId: string; revision: string }) => void;
  onChangeLanguage: (next: string) => void;
  onChangeReturnTimestamps: (next: boolean) => void;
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

        </div>
      </Section>
    </div>
  );
}
