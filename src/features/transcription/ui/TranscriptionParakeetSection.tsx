import { useMemo } from 'react';

import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import { NumberSettingField } from './NumberSettingField';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export function TranscriptionParakeetSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
    visible: boolean;
}) {
    const encoderBackendItems = useMemo(
        () => [
            { id: 'auto', label: 'Auto', sublabel: 'DirectML if available' },
            { id: 'cpu_only', label: 'CPU only' },
        ],
        [],
    );

    if (!props.visible) return null;

    return (
        <Section title="Parakeet TDT Tuning">
            <div className="space-y-3">
                <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="min-w-0">
                        <div className="text-xs font-semibold text-slate-200">
                            Skip low-level audio
                        </div>
                        <div className="text-xs text-slate-500">
                            Treat near-silence/noise as empty.
                        </div>
                    </div>
                    <input
                        type="checkbox"
                        checked={props.data.parakeetTdt.skipLowLevelEnabled}
                        onChange={(e) =>
                            props.actions.onChangeParakeetTdt({
                                skipLowLevelEnabled: e.currentTarget.checked,
                            })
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
                        <div className="text-xs font-semibold text-slate-200">
                            Drop punctuation-only output
                        </div>
                        <div className="text-xs text-slate-500">
                            Avoid outputs like “.” on noise.
                        </div>
                    </div>
                    <input
                        type="checkbox"
                        checked={props.data.parakeetTdt.dropPunctOnly}
                        onChange={(e) =>
                            props.actions.onChangeParakeetTdt({
                                dropPunctOnly: e.currentTarget.checked,
                            })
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
                                    encoderBackend: nextId === 'cpu_only' ? 'cpu_only' : 'auto',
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
    );
}
