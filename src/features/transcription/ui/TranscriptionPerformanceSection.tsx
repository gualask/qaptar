import { useMemo } from 'react';

import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export function TranscriptionPerformanceSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
}) {
    const cpuChoices = useMemo(() => {
        const max = typeof navigator !== 'undefined' ? (navigator.hardwareConcurrency ?? 8) : 8;
        const n = Math.max(1, Math.min(64, max));
        const values = [0, ...Array.from({ length: n }, (_, i) => i + 1)];
        return values;
    }, []);

    const cpuChoiceItems = useMemo(
        () =>
            cpuChoices.map((v) => ({
                id: String(v),
                label: v === 0 ? 'Auto' : `${v}`,
            })),
        [cpuChoices],
    );

    return (
        <Section title="Performance">
            <div className="space-y-3">
                <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                        CPU threads
                    </div>
                    <div className="mt-1 text-xs text-slate-500">
                        Auto uses runtime defaults. Lower values keep the system responsive.
                    </div>
                    <div className="mt-2">
                        <DropdownSelect
                            searchable={false}
                            items={cpuChoiceItems}
                            valueId={String(props.data.cpuThreads)}
                            onChange={(nextId) => {
                                const parsed = Number.parseInt(nextId, 10);
                                props.actions.onChangeCpuThreads(
                                    Number.isFinite(parsed) ? parsed : 0,
                                );
                            }}
                        />
                    </div>
                </div>
            </div>
        </Section>
    );
}
