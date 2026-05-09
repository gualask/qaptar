import { useMemo } from 'react';

import { TranscriptionChunkingSection } from './TranscriptionChunkingSection';
import { TranscriptionMaintenanceSection } from './TranscriptionMaintenanceSection';
import { TranscriptionModelSection } from './TranscriptionModelSection';
import { TranscriptionParakeetSection } from './TranscriptionParakeetSection';
import { TranscriptionPerformanceSection } from './TranscriptionPerformanceSection';
import { TranscriptionRunOptionsSection } from './TranscriptionRunOptionsSection';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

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
    const showParakeetTuning = selectedModel?.kind === 'parakeet_tdt';

    return (
        <div className="space-y-5">
            <TranscriptionModelSection
                data={props.data}
                actions={props.actions}
                selectedModel={selectedModel}
            />
            <TranscriptionRunOptionsSection data={props.data} actions={props.actions} />
            <TranscriptionPerformanceSection data={props.data} actions={props.actions} />
            <TranscriptionChunkingSection data={props.data} actions={props.actions} />
            <TranscriptionParakeetSection
                data={props.data}
                actions={props.actions}
                visible={showParakeetTuning}
            />
            <TranscriptionMaintenanceSection data={props.data} actions={props.actions} />
        </div>
    );
}
