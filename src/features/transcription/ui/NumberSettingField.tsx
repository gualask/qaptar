import { IconHelpCircle } from '@tabler/icons-react';
import { useEffect, useMemo, useState } from 'react';

import { cx } from '@/shared/cx';

type NumberSettingFieldProps = {
    label: string;
    description?: string;
    tooltip?: string;
    value: number;
    onChange: (next: number) => void;
    min?: number;
    max?: number;
    step?: number;
    disabled?: boolean;
    mode?: 'inline' | 'stacked';
    containerClassName?: string;
    labelClassName?: string;
    descriptionClassName?: string;
    inputClassName?: string;
};

function formatNumber(value: number) {
    return Number.isInteger(value) ? `${value}` : `${value}`;
}

function validateNumberInput(args: { raw: string; min?: number; max?: number; step?: number }) {
    const trimmed = args.raw.trim();
    if (trimmed.length === 0) return { value: null as number | null, error: 'Value is required.' };

    const normalized = trimmed.replace(',', '.');
    const parsed = Number(normalized);
    if (!Number.isFinite(parsed))
        return { value: null as number | null, error: 'Enter a valid number.' };

    if (typeof args.min === 'number' && parsed < args.min) {
        return { value: null as number | null, error: `Minimum ${formatNumber(args.min)}.` };
    }

    if (typeof args.max === 'number' && parsed > args.max) {
        return { value: null as number | null, error: `Maximum ${formatNumber(args.max)}.` };
    }

    if (typeof args.step === 'number' && args.step > 0) {
        const base = typeof args.min === 'number' ? args.min : 0;
        const stepCount = (parsed - base) / args.step;
        const nearestStep = Math.round(stepCount);
        if (Math.abs(stepCount - nearestStep) > 1e-6) {
            return {
                value: null as number | null,
                error: `Use increments of ${formatNumber(args.step)}.`,
            };
        }
    }

    return { value: parsed, error: null as string | null };
}

export function NumberSettingField(props: NumberSettingFieldProps) {
    const mode = props.mode ?? 'inline';
    const [rawValue, setRawValue] = useState<string>(() => String(props.value));
    const [errorMessage, setErrorMessage] = useState<string | null>(null);

    useEffect(() => {
        setRawValue(String(props.value));
    }, [props.value]);

    const inputError = useMemo(() => errorMessage, [errorMessage]);

    const inputBaseClassName = cx(
        mode === 'inline' ? 'w-20' : 'w-full mt-1',
        'px-3 py-2 rounded-xl text-xs font-mono tabular-nums',
        'bg-slate-900/40 border text-white placeholder:text-slate-600',
        'transition-all outline-none',
        inputError
            ? 'border-rose-500/60 focus:ring-2 focus:ring-rose-500/60 focus:border-transparent'
            : 'border-slate-800 focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent',
        props.inputClassName,
    );

    const applyNextValue = (nextRaw: string, source: 'change' | 'blur') => {
        setRawValue(nextRaw);
        const validation = validateNumberInput({
            raw: nextRaw,
            min: props.min,
            max: props.max,
            step: props.step,
        });
        setErrorMessage(validation.error);

        if (validation.error == null && validation.value != null) {
            props.onChange(validation.value);
            if (source === 'blur') setRawValue(String(validation.value));
        }
    };

    return (
        <div
            className={cx(
                'rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2',
                props.containerClassName,
            )}
        >
            {mode === 'inline' ? (
                <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                        <div
                            className={cx(
                                'text-xs font-semibold text-slate-200',
                                props.labelClassName,
                            )}
                        >
                            <span>{props.label}</span>
                            {props.tooltip ? (
                                <span
                                    className="ml-1.5 align-middle text-slate-500"
                                    title={props.tooltip}
                                >
                                    <IconHelpCircle className="inline-block h-3.5 w-3.5" />
                                </span>
                            ) : null}
                        </div>
                        {props.description ? (
                            <div
                                className={cx('text-xs text-slate-500', props.descriptionClassName)}
                            >
                                {props.description}
                            </div>
                        ) : null}
                    </div>
                    <input
                        type="text"
                        inputMode="decimal"
                        value={rawValue}
                        disabled={props.disabled}
                        onChange={(event) => applyNextValue(event.currentTarget.value, 'change')}
                        onBlur={(event) => applyNextValue(event.currentTarget.value, 'blur')}
                        className={inputBaseClassName}
                        aria-label={props.label}
                    />
                </div>
            ) : (
                <div>
                    <div
                        className={cx('text-xs font-semibold text-slate-200', props.labelClassName)}
                    >
                        <span>{props.label}</span>
                        {props.tooltip ? (
                            <span
                                className="ml-1.5 align-middle text-slate-500"
                                title={props.tooltip}
                            >
                                <IconHelpCircle className="inline-block h-3.5 w-3.5" />
                            </span>
                        ) : null}
                    </div>
                    {props.description ? (
                        <div className={cx('text-xs text-slate-500', props.descriptionClassName)}>
                            {props.description}
                        </div>
                    ) : null}
                    <input
                        type="text"
                        inputMode="decimal"
                        value={rawValue}
                        disabled={props.disabled}
                        onChange={(event) => applyNextValue(event.currentTarget.value, 'change')}
                        onBlur={(event) => applyNextValue(event.currentTarget.value, 'blur')}
                        className={inputBaseClassName}
                        aria-label={props.label}
                    />
                </div>
            )}

            {inputError ? <div className="mt-1 text-[10px] text-rose-300">{inputError}</div> : null}
        </div>
    );
}
