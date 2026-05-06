import type { PropsWithChildren, ReactNode } from 'react';

import { cx } from '@/shared/cx';

export function Section(
    props: PropsWithChildren<{
        title: string;
        className?: string;
        titleRight?: ReactNode;
    }>,
) {
    return (
        <div className={cx('space-y-2', props.className)}>
            <div className="flex items-center justify-between gap-3">
                <div className="text-[10px] font-bold uppercase tracking-[0.15em] text-slate-500">
                    {props.title}
                </div>
                {props.titleRight ? <div className="shrink-0">{props.titleRight}</div> : null}
            </div>
            {props.children}
        </div>
    );
}
