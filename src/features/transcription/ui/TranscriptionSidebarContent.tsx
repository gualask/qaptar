import { FileAudio } from "lucide-react";

import { cx } from "@/shared/cx";
import { Button } from "@/shared/ui/Button";
import { DropdownSelect } from "@/shared/ui/DropdownSelect";
import { Section } from "@/shared/ui/Section";
import {
  BUILTIN_TRANSCRIPTION_MODELS,
  builtinModelById,
  builtinModelIdFromRepoId,
} from "@/features/transcription/model/builtinModels";
import type { ModelDownloadProgress } from "@/types";

export type TranscriptionSidebarData = {
  wavPath: string | null;
  modelRepoId: string;
  modelRevision: string;
  language: string;
  returnTimestamps: boolean;
  modelDownload: ModelDownloadProgress | null;
};

export type TranscriptionSidebarActions = {
  onChooseWav: () => void;
  onClearWav: () => void;
  onChangeModelRepoId: (next: string) => void;
  onChangeModelRevision: (next: string) => void;
  onChangeLanguage: (next: string) => void;
  onChangeReturnTimestamps: (next: boolean) => void;
};

export function TranscriptionSidebarContent(props: {
  data: TranscriptionSidebarData;
  actions: TranscriptionSidebarActions;
}) {
  const selectedBuiltinId = builtinModelIdFromRepoId(props.data.modelRepoId);
  const valueId = selectedBuiltinId ?? "__custom__";
  const items = [
    ...BUILTIN_TRANSCRIPTION_MODELS.map((m) => ({
      id: m.id,
      label: m.label,
      sublabel: `${m.sublabel} — ${m.repoId}`,
      searchText: `${m.label} ${m.repoId}`,
    })),
    ...(selectedBuiltinId
      ? []
      : [
          {
            id: "__custom__",
            label: "Custom",
            sublabel: props.data.modelRepoId.trim() || "(empty)",
            disabled: true,
          },
        ]),
  ];

  return (
    <div className="space-y-5">
      <Section title="Input">
        <div className="space-y-2">
          <Button type="button" size="sm" variant="secondary" onClick={props.actions.onChooseWav}>
            <FileAudio className="h-4 w-4" />
            Choose WAV…
          </Button>

          {props.data.wavPath ? (
            <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
              <div className="text-[10px] font-bold uppercase tracking-[0.15em] text-slate-600">
                Selected
              </div>
              <div className="mt-1 text-xs text-slate-300 break-words">{props.data.wavPath}</div>
              <button
                type="button"
                onClick={props.actions.onClearWav}
                className="mt-2 text-xs font-semibold text-slate-500 hover:text-slate-200 transition-colors"
              >
                Clear
              </button>
            </div>
          ) : (
            <div className="text-xs text-slate-500">Pick a WAV file to start.</div>
          )}
        </div>
      </Section>

      <Section title="Model">
        <div className="space-y-3">
          <DropdownSelect
            label="Model"
            placeholder="Select model…"
            items={items}
            valueId={valueId}
            searchable={false}
            onChange={(nextId) => {
              const m = builtinModelById(nextId);
              if (!m) return;
              props.actions.onChangeModelRepoId(m.repoId);
              props.actions.onChangeModelRevision(m.revision ?? "");
            }}
          />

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

          {props.data.modelDownload ? (
            <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
              <div className="flex items-center justify-between gap-2">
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
            </div>
          ) : null}
        </div>
      </Section>
    </div>
  );
}
