import type { ButtonHTMLAttributes } from 'react';

import { cx } from '@/shared/cx';

export function Button(
    props: ButtonHTMLAttributes<HTMLButtonElement> & {
        variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
        size?: 'sm' | 'md' | 'lg' | 'icon';
    },
) {
    const { className, variant = 'secondary', size = 'md', ...rest } = props;

    return (
        <button
            {...rest}
            className={cx(
                'inline-flex items-center justify-center gap-2 rounded-xl font-semibold transition',
                'disabled:opacity-50 disabled:cursor-not-allowed',
                size === 'sm'
                    ? 'px-3 py-1.5 text-xs'
                    : size === 'lg'
                      ? 'px-5 py-2.5 text-sm'
                      : size === 'icon'
                        ? 'h-8 w-8 p-0 text-sm'
                        : 'px-4 py-2 text-sm',
                variant === 'primary'
                    ? 'bg-emerald-500 text-slate-950 hover:bg-emerald-400'
                    : variant === 'danger'
                      ? 'bg-rose-500 text-slate-950 hover:bg-rose-400 border border-rose-300/40'
                      : variant === 'ghost'
                        ? 'bg-transparent hover:bg-white/5 border border-white/10'
                        : 'bg-slate-800 text-slate-100 hover:bg-slate-700 border border-slate-700',
                className,
            )}
        />
    );
}
