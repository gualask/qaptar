import type { ReactNode } from 'react';

import { cx } from '@/shared/cx';
import { type Tone, toneClasses } from './tone';

export function Badge(props: {
    children: ReactNode;
    tone?: Tone;
    monospace?: boolean;
    className?: string;
}) {
    const tone = props.tone ?? 'neutral';

    return (
        <span
            className={cx(
                'rounded-md border px-1.5 py-0.5 text-[10px] uppercase tracking-[0.08em]',
                props.monospace ? 'font-mono tabular-nums' : 'font-bold',
                toneClasses(tone, ['fg', 'bg', 'border']),
                props.className,
            )}
        >
            {props.children}
        </span>
    );
}
