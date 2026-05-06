import type { PropsWithChildren } from 'react';

import { cx } from '@/shared/cx';

export function Panel(
    props: PropsWithChildren<{ className?: string; variant?: 'glass' | 'solid' | 'deep' }>,
) {
    const variant = props.variant ?? 'glass';
    return (
        <div
            className={cx(
                'rounded-2xl border',
                variant === 'glass'
                    ? 'bg-white/5 border-white/10 backdrop-blur'
                    : variant === 'deep'
                      ? 'bg-slate-950/40 border-white/10 backdrop-blur'
                      : 'bg-slate-900/40 border-slate-800',
                props.className,
            )}
        >
            {props.children}
        </div>
    );
}
