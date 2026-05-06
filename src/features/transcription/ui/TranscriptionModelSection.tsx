import { IconRotate } from '@tabler/icons-react';
import { useMemo } from 'react';
import type { SupportedTranscriptionModel } from '@/features/transcription/model/transcriptionTypes';
import { cx } from '@/shared/cx';
import { Button } from '@/shared/ui/Button';
import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';
import { useModelDownloadStats } from './useModelDownloadStats';

export function TranscriptionModelSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
    selectedModel: SupportedTranscriptionModel | null;
}) {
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

    return (
        <Section title="Model">
            <div className="space-y-3">
                {props.data.supportedModels.length === 0 ? (
                    <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
                        No supported models available.
                    </div>
                ) : null}

                <DropdownSelect
                    placeholder="Select model…"
                    items={items}
                    valueId={props.selectedModel?.id ?? null}
                    disabled={props.data.supportedModels.length === 0}
                    searchable={false}
                    onChange={(nextId) => {
                        const selected = props.data.supportedModels.find(
                            (model) => model.id === nextId,
                        );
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
                            Downloading model
                        </div>
                        <div className="mt-1 flex items-center justify-between gap-2">
                            <div className="text-xs text-slate-300 truncate">
                                {props.data.modelDownload.filename}
                            </div>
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
                                <div className="truncate">
                                    Size: {downloadStats.downloadedLabel}
                                </div>
                                <div className="truncate">Speed: {downloadStats.speedLabel}</div>
                                <div className="truncate">ETA: {downloadStats.etaLabel}</div>
                            </div>
                        ) : null}
                        <div className="mt-1 text-[10px] text-slate-500">
                            Downloaded once, then reused from cache.
                        </div>
                    </div>
                ) : null}

                <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                        Effective model
                    </div>
                    {props.selectedModel ? (
                        <div className="mt-1 text-xs text-slate-300 break-words">
                            {props.selectedModel.repoId}
                            {props.selectedModel.revision ? (
                                <span className="text-slate-500">
                                    @{props.selectedModel.revision}
                                </span>
                            ) : null}
                        </div>
                    ) : (
                        <div className="mt-1 text-xs text-slate-500">No model selected.</div>
                    )}
                </div>

                <div className="flex items-center justify-between gap-2">
                    <div className="min-w-0">
                        <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                            Language (optional)
                        </div>
                        <div className="text-xs text-slate-500">Examples: en, it, fr.</div>
                    </div>
                    <input
                        value={props.data.language}
                        onChange={(e) => props.actions.onChangeLanguage(e.currentTarget.value)}
                        placeholder="auto"
                        className={cx(
                            'w-24 px-3 py-2 rounded-xl text-xs',
                            'bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-600',
                            'focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none',
                        )}
                    />
                </div>

                <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="min-w-0">
                        <div className="text-xs font-semibold text-slate-200">Timestamps</div>
                        <div className="text-xs text-slate-500">
                            Include segment timestamps (slower).
                        </div>
                    </div>
                    <input
                        type="checkbox"
                        checked={props.data.returnTimestamps}
                        onChange={(e) =>
                            props.actions.onChangeReturnTimestamps(e.currentTarget.checked)
                        }
                        className="h-4 w-4 accent-emerald-400"
                    />
                </label>

                <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="min-w-0">
                        <div className="text-xs font-semibold text-slate-200">
                            Persist as defaults
                        </div>
                        <div className="text-xs text-slate-500">
                            If off, these settings apply only to the next run.
                        </div>
                    </div>
                    <input
                        type="checkbox"
                        checked={props.data.persistAsDefaults}
                        onChange={(e) =>
                            props.actions.onChangePersistAsDefaults(e.currentTarget.checked)
                        }
                        className="h-4 w-4 accent-emerald-400"
                    />
                </label>

                <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        onClick={props.actions.onReleaseResources}
                        title="Release model resources from memory"
                        className="w-full"
                    >
                        <IconRotate className="h-3.5 w-3.5" />
                        Release model memory
                    </Button>
                </div>
            </div>
        </Section>
    );
}
