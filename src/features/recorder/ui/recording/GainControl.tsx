import { IconRotate } from '@tabler/icons-react';

import { cx } from '@/shared/cx';
import { Button } from '@/shared/ui/Button';

function formatGainDb(db: number) {
    if (!Number.isFinite(db)) return '0 dB';
    const rounded = Math.round(db);
    if (rounded === 0) return '0 dB';
    return `${rounded > 0 ? '+' : ''}${rounded} dB`;
}

export function GainControl(props: {
    variant: 'system' | 'mic';
    disabled?: boolean;
    gainDb: number;
    onChangeGainDb: (next: number) => void;
    orientation?: 'horizontal' | 'vertical';
}) {
    const disabled = !!props.disabled;
    const orientation = props.orientation ?? 'horizontal';

    if (orientation === 'vertical') {
        return (
            <div
                className={cx(
                    'h-full flex flex-col items-center gap-1.5',
                    disabled && 'opacity-50',
                )}
            >
                <div className="font-mono text-[9px] tabular-nums text-slate-300 leading-none">
                    {formatGainDb(props.gainDb)}
                </div>

                <input
                    type="range"
                    min={-24}
                    max={12}
                    step={1}
                    value={Math.round(props.gainDb)}
                    disabled={disabled}
                    onChange={(e) => props.onChangeGainDb(Number(e.currentTarget.value))}
                    className={cx(
                        'flex-1 min-h-0 w-5',
                        '[writing-mode:vertical-rl] [direction:rtl]',
                        'accent-slate-300',
                        props.variant === 'mic' ? 'accent-fuchsia-400' : 'accent-emerald-400',
                        disabled && 'cursor-not-allowed',
                    )}
                    aria-label="Gain"
                />

                <Button
                    type="button"
                    size="icon"
                    variant="ghost"
                    disabled={disabled || Math.round(props.gainDb) === 0}
                    onClick={() => props.onChangeGainDb(0)}
                    aria-label="Reset gain"
                    title="Reset gain"
                    className="h-7 w-7"
                >
                    <IconRotate className="h-3.5 w-3.5" />
                </Button>
            </div>
        );
    }

    return (
        <div className={cx('w-full space-y-2', disabled && 'opacity-50')}>
            <div className="flex items-center justify-between gap-2">
                <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                    Gain
                </div>
                <div className="font-mono text-[10px] tabular-nums text-slate-300">
                    {formatGainDb(props.gainDb)}
                </div>
            </div>

            <input
                type="range"
                min={-24}
                max={12}
                step={1}
                value={Math.round(props.gainDb)}
                disabled={disabled}
                onChange={(e) => props.onChangeGainDb(Number(e.currentTarget.value))}
                className={cx(
                    'w-full',
                    props.variant === 'mic' ? 'accent-fuchsia-400' : 'accent-emerald-400',
                    disabled && 'cursor-not-allowed',
                )}
                aria-label="Gain"
            />

            <Button
                type="button"
                size="sm"
                variant="ghost"
                disabled={disabled || Math.round(props.gainDb) === 0}
                onClick={() => props.onChangeGainDb(0)}
                className="w-full"
            >
                <IconRotate className="h-3.5 w-3.5" />
                Reset
            </Button>
        </div>
    );
}
