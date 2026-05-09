import type { ReactNode } from 'react';

import { IconTile } from '@/shared/ui/IconTile';
import { Panel } from '@/shared/ui/Panel';

export function PathDisplayRow(props: {
    icon: ReactNode;
    primaryText: string;
    secondaryText: string;
    actions: ReactNode;
}) {
    return (
        <Panel className="px-4 py-2.5">
            <div className="flex items-center justify-between gap-3">
                <div className="flex min-w-0 items-center gap-3">
                    <IconTile>{props.icon}</IconTile>
                    <div className="min-w-0">
                        <div className="truncate font-mono text-xs text-slate-300">
                            {props.primaryText}
                        </div>
                        <div className="truncate text-caption">{props.secondaryText}</div>
                    </div>
                </div>

                <div className="flex shrink-0 gap-2">{props.actions}</div>
            </div>
        </Panel>
    );
}
