import type { ReactNode } from 'react';

import { Panel } from '@/shared/ui/Panel';

export function PathInputCard(props: {
    icon: ReactNode;
    primaryText: string;
    secondaryText: string;
    actions: ReactNode;
}) {
    return (
        <Panel className="px-4 py-2.5">
            <div className="flex items-center justify-between gap-3">
                <div className="flex min-w-0 items-center gap-3">
                    <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-slate-800 text-slate-400 border border-slate-700">
                        {props.icon}
                    </div>
                    <div className="min-w-0">
                        <div className="truncate font-mono text-xs text-slate-300">
                            {props.primaryText}
                        </div>
                        <div className="truncate text-[10px] text-slate-500">
                            {props.secondaryText}
                        </div>
                    </div>
                </div>

                <div className="flex shrink-0 gap-2">{props.actions}</div>
            </div>
        </Panel>
    );
}
