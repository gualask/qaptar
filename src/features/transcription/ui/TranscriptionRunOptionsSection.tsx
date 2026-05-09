import { IconRotate } from '@tabler/icons-react';

import { Button } from '@/shared/ui/Button';
import { Section } from '@/shared/ui/Section';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export function TranscriptionRunOptionsSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
}) {
    return (
        <Section collapsible title="Run options">
            <div className="space-y-3">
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
