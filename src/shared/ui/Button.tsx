import { IconLoader2 } from '@tabler/icons-react';
import type { ButtonHTMLAttributes } from 'react';

import { cx } from '@/shared/cx';

export function Button(
    props: ButtonHTMLAttributes<HTMLButtonElement> & {
        variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
        size?: 'sm' | 'md' | 'lg' | 'icon';
        loading?: boolean;
    },
) {
    const {
        className,
        variant = 'secondary',
        size = 'md',
        loading = false,
        disabled,
        children,
        ...rest
    } = props;

    const isDisabled = disabled || loading;

    return (
        <button
            {...rest}
            disabled={isDisabled}
            aria-busy={loading || undefined}
            className={cx(
                'inline-flex items-center justify-center gap-2 rounded-xl font-semibold',
                'transition-colors duration-150',
                'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400/60 focus-visible:ring-offset-1 focus-visible:ring-offset-slate-950',
                'disabled:opacity-50 disabled:cursor-not-allowed',
                size === 'sm'
                    ? 'px-3 py-1.5 text-xs'
                    : size === 'lg'
                      ? 'px-5 py-2.5 text-sm'
                      : size === 'icon'
                        ? 'h-8 w-8 p-0 text-sm'
                        : 'px-4 py-2 text-sm',
                variant === 'primary'
                    ? 'bg-emerald-500 text-slate-950 hover:bg-emerald-400 border border-emerald-300/40'
                    : variant === 'danger'
                      ? 'bg-rose-500 text-slate-950 hover:bg-rose-400 border border-rose-300/40'
                      : variant === 'ghost'
                        ? 'bg-transparent hover:bg-white/5 border border-white/10'
                        : 'bg-slate-800 text-slate-100 hover:bg-slate-700 border border-slate-700',
                className,
            )}
        >
            {loading ? (
                <IconLoader2
                    className={cx(
                        'animate-spin',
                        size === 'sm' || size === 'icon' ? 'h-3.5 w-3.5' : 'h-4 w-4',
                    )}
                    aria-hidden
                />
            ) : null}
            {children}
        </button>
    );
}
