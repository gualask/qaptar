import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type { RenderDeviceInfo } from '@/types';

function labelForDefault(devices: RenderDeviceInfo[], kind: 'default' | 'communications') {
    const device =
        kind === 'default'
            ? devices.find((d) => d.is_default)
            : devices.find((d) => d.is_default_communications);
    if (!device)
        return kind === 'default' ? 'Default output device' : 'Default communications device';
    return kind === 'default'
        ? `Default (${device.name})`
        : `Default communications (${device.name})`;
}

export function OutputDeviceRow(props: {
    isWindows: boolean;
    devices: RenderDeviceInfo[];
    renderDeviceId: string | null;
    disabled: boolean;
    onChangeRenderDeviceId: (next: string | null) => void;
}) {
    if (!props.isWindows) return null;

    const items = [
        { id: '', label: labelForDefault(props.devices, 'default') },
        { id: 'communications', label: labelForDefault(props.devices, 'communications') },
        ...props.devices.map((d) => ({ id: d.id, label: d.name })),
    ];

    const valueId = props.renderDeviceId ?? '';

    return (
        <Section title="Output Device">
            <DropdownSelect
                items={items}
                valueId={valueId}
                onChange={(id) => props.onChangeRenderDeviceId(id === '' ? null : id)}
                searchable
                disabled={props.disabled}
            />
            <div className="mt-2 text-xs text-slate-500">
                Used for system mix capture and per-app audio detection (start/wait).
            </div>
        </Section>
    );
}
