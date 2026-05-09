import { Section } from '@/shared/ui/Section';
import { NumberSettingField } from './NumberSettingField';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from './transcriptionSidebarTypes';

export function TranscriptionChunkingSection(props: {
    data: TranscriptionSidebarData;
    actions: TranscriptionSidebarActions;
}) {
    return (
        <Section collapsible title="Chunking">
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
    );
}
