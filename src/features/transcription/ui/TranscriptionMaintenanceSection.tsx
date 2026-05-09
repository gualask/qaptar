import { IconTrash } from '@tabler/icons-react';

import { Button } from '@/shared/ui/Button';
import { Section } from '@/shared/ui/Section';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export function TranscriptionMaintenanceSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
}) {
    return (
        <Section collapsible title="Maintenance">
            <div className="space-y-3">
                <div className="rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2">
                    <div className="text-xs text-slate-500 mb-2">Keep the 8 most recent runs.</div>
                    <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                            if (
                                !window.confirm(
                                    'Delete older runs and keep the 8 most recent runs?',
                                )
                            )
                                return;
                            props.actions.onCleanOldRuns();
                        }}
                        disabled={props.data.isRunning}
                        title="Delete older runs"
                        className="w-full"
                    >
                        <IconTrash className="h-3.5 w-3.5" />
                        Clean old runs
                    </Button>
                </div>
            </div>
        </Section>
    );
}
