import type { PropsWithChildren } from 'react';

import { cx } from '@/shared/cx';

export function Panel(
    props: PropsWithChildren<{ className?: string; variant?: 'solid' | 'overlay' }>,
) {
    const variant = props.variant ?? 'solid';
    return (
        <div
            className={cx(
                'rounded-2xl border',
                variant === 'overlay'
                    ? 'bg-slate-950/85 border-slate-800 backdrop-blur'
                    : 'bg-slate-900/40 border-slate-800',
                props.className,
            )}
        >
            {props.children}
        </div>
    );
}
