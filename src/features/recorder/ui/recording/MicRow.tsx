import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type { MicModeId } from '@/types';

export function MicRow(props: {
    isWindows: boolean;
    micMode: MicModeId;
    onChangeMicMode: (next: MicModeId) => void;
}) {
    const items: Array<{ id: MicModeId; label: string }> = [
        { id: 'off', label: 'Off' },
        { id: 'on', label: 'On' },
        ...(props.isWindows ? [{ id: 'auto' as const, label: 'Auto (gated)' }] : []),
    ];

    return (
        <Section title="Microphone">
            <DropdownSelect
                items={items}
                valueId={props.micMode}
                onChange={(next) => props.onChangeMicMode(next as MicModeId)}
                searchable={false}
            />
        </Section>
    );
}
