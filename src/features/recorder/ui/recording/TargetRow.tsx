import { DropdownSelect } from '@/shared/ui/DropdownSelect';
import { Section } from '@/shared/ui/Section';
import type { CaptureMode } from '@/types';

export function TargetRow(props: {
    isWindows: boolean;
    captureMode: CaptureMode;
    onChangeCaptureMode: (next: CaptureMode) => void;
}) {
    return (
        <Section title="Audio Source">
            <DropdownSelect
                items={[
                    { id: 'SystemMix', label: 'System Mix' },
                    ...(props.isWindows ? [{ id: 'App', label: 'App (WIP)' }] : []),
                ]}
                valueId={props.captureMode.type}
                onChange={(value) => {
                    if (value === 'SystemMix') {
                        props.onChangeCaptureMode({ type: 'SystemMix' });
                    } else if (value === 'App') {
                        props.onChangeCaptureMode({ type: 'App', selected_app: null });
                    }
                }}
                searchable={false}
            />

            {props.captureMode.type === 'App' ? (
                <div className="pt-2 text-xs text-slate-500">
                    App selection happens when you press Start.
                </div>
            ) : null}
        </Section>
    );
}
