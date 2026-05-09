import { IconHelpCircle } from '@tabler/icons-react';
import { useMemo } from 'react';
import {
    describeReason,
    useParakeetResolution,
} from '@/features/transcription/model/useParakeetResolution';
import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import { NumberSettingField } from './NumberSettingField';

function HelpIcon(props: { title: string }) {
    return (
        <span className="ml-1.5 inline-flex align-middle text-slate-500" title={props.title}>
            <IconHelpCircle className="inline-block h-3.5 w-3.5" />
        </span>
    );
}

import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export function TranscriptionParakeetSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
    visible: boolean;
    onError?: (message: string) => void;
}) {
    const encoderBackendItems = useMemo(
        () => [
            { id: 'auto', label: 'Auto', sublabel: 'Hardware-accelerated when available' },
            { id: 'cpu_only', label: 'CPU only' },
        ],
        [],
    );

    const precisionItems = useMemo(
        () => [
            { id: 'auto', label: 'Auto', sublabel: 'Decided from hardware' },
            { id: 'quality', label: 'Quality', sublabel: 'FP32 encoder' },
            { id: 'balanced', label: 'Balanced', sublabel: 'INT8 encoder · FP32 decoder' },
        ],
        [],
    );

    const resolution = useParakeetResolution({
        enabled: props.visible,
        encoderBackend: props.data.parakeetTdt.encoderBackend,
        precisionOverride: props.data.parakeetTdt.precisionOverride,
        onError: props.onError,
    });

    if (!props.visible) return null;

    return (
        <Section collapsible title="Parakeet TDT Tuning">
            <div className="space-y-3">
                <label className="flex items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="min-w-0">
                        <div className="text-xs font-semibold text-slate-200">
                            Skip low-level audio
                        </div>
                        <div className="text-xs text-slate-500">
                            Skip near-silent segments to save compute and avoid spurious outputs on
                            background noise.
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
                        description="Skip segments whose RMS energy stays below this. Range 0.000 to 0.200."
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
                        description="Also skip if peak amplitude stays below this. Range 0.000 to 1.000."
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
                    <div className="text-meta">
                        Encoder backend
                        <HelpIcon title="How the model encoder runs. Auto picks the fastest available accelerator (CoreML on Apple Silicon, CUDA on NVIDIA, CPU otherwise). Force CPU only if accelerators cause issues." />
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
                    {resolution ? (
                        <div className="mt-2 text-[11px] text-slate-500">
                            {describeReason(resolution)}
                        </div>
                    ) : null}
                </div>

                <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="text-meta">
                        Precision <span className="text-slate-600">(advanced)</span>
                        <HelpIcon title="Numeric precision used by the encoder (FP32 quality, lower = faster but slightly less accurate). Auto picks the best for your hardware." />
                    </div>
                    <div className="mt-1">
                        <DropdownSelect
                            searchable={false}
                            items={precisionItems}
                            valueId={props.data.parakeetTdt.precisionOverride}
                            onChange={(nextId) =>
                                props.actions.onChangeParakeetTdt({
                                    precisionOverride:
                                        nextId === 'quality'
                                            ? 'quality'
                                            : nextId === 'balanced'
                                              ? 'balanced'
                                              : 'auto',
                                })
                            }
                        />
                    </div>
                    <div className="mt-1 text-[10px] text-slate-600">
                        Force a precision regardless of detected hardware.
                    </div>
                </div>

                <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2 text-xs text-slate-500">
                    Note: Parakeet TDT ignores explicit language hints; language is auto-detected.
                </div>
            </div>
        </Section>
    );
}
