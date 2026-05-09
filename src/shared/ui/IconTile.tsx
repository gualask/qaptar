import type { ReactNode } from 'react';

import { cx } from '@/shared/cx';
import { type Tone, toneClasses } from './tone';

type IconTileSize = 'sm' | 'md' | 'lg';

const SIZE_CLASS: Record<IconTileSize, string> = {
    sm: 'h-8 w-8 rounded-lg',
    md: 'h-9 w-9 rounded-xl',
    lg: 'h-12 w-12 rounded-lg',
};

export function IconTile(props: {
    children: ReactNode;
    tone?: Tone;
    size?: IconTileSize;
    className?: string;
}) {
    const tone = props.tone ?? 'neutral';
    const size = props.size ?? 'md';

    return (
        <div
            className={cx(
                'flex shrink-0 items-center justify-center border',
                SIZE_CLASS[size],
                tone === 'neutral'
                    ? 'bg-slate-800 text-slate-400 border-slate-700'
                    : cx(toneClasses(tone, ['iconBg', 'iconFg']), 'border-transparent'),
                props.className,
            )}
        >
            {props.children}
        </div>
    );
}
