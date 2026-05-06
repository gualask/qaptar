import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type { MicModeId } from '@/types';

export function MicRow(props: { micMode: MicModeId; onChangeMicMode: (next: MicModeId) => void }) {
    return (
        <Section title="Microphone">
            <DropdownSelect
                items={[
                    { id: 'off', label: 'Off' },
                    { id: 'on', label: 'On' },
                    { id: 'auto', label: 'Auto (gated)' },
                ]}
                valueId={props.micMode}
                onChange={(next) => props.onChangeMicMode(next as MicModeId)}
                searchable={false}
            />
        </Section>
    );
}
