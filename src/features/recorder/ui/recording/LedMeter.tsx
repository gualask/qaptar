import type { ReactNode } from 'react';
import { useRef } from 'react';
import { cx } from '@/shared/cx';
import { normalizeDbfs } from '@/shared/meter';
import type { LevelMeterSample } from '@/types';
import { GainControl } from './GainControl';

function segmentClass(indexFromBottom: number, segments: number, variant: 'system' | 'mic') {
    const t = (indexFromBottom + 1) / segments;
    if (variant === 'mic') {
        if (t >= 0.9) return 'bg-fuchsia-300 shadow-[0_0_10px_rgba(217,70,239,0.35)]';
        if (t >= 0.75) return 'bg-fuchsia-400 shadow-[0_0_10px_rgba(192,38,211,0.30)]';
        return 'bg-fuchsia-500 shadow-[0_0_10px_rgba(168,85,247,0.25)]';
    }

    if (t >= 0.9) return 'bg-emerald-300 shadow-[0_0_10px_rgba(52,211,153,0.35)]';
    if (t >= 0.75) return 'bg-emerald-400 shadow-[0_0_10px_rgba(16,185,129,0.30)]';
    return 'bg-emerald-500 shadow-[0_0_10px_rgba(16,185,129,0.25)]';
}

function formatDbfs(dbfs: number) {
    if (!Number.isFinite(dbfs)) return '-120';
    if (dbfs <= -119.5) return '-120';
    return dbfs.toFixed(0);
}

function MeterStateLabel(props: { state: MeterState; sample: LevelMeterSample | null }) {
    if (props.state === 'off') return <span className="text-slate-600">Off</span>;
    if (props.state === 'idle') return <span className="text-slate-600">Idle</span>;
    if (props.state === 'awaiting') {
        return (
            <span className="inline-flex items-center gap-1.5 text-slate-400">
                <span className="h-1.5 w-1.5 rounded-full bg-slate-500 animate-pulse" />
                Listening…
            </span>
        );
    }
    if (props.state === 'silent') {
        return (
            <span className="inline-flex items-center gap-1.5 text-slate-500">
                <span className="h-1.5 w-1.5 rounded-full bg-slate-600" />
                Silent
            </span>
        );
    }
    return (
        <span className="text-slate-300">
            RMS {formatDbfs(props.sample?.rms_dbfs ?? -120)} · PEAK{' '}
            {formatDbfs(props.sample?.peak_dbfs ?? -120)} dBFS
        </span>
    );
}

const SILENCE_DBFS_THRESHOLD = -90;

type MeterState = 'off' | 'idle' | 'awaiting' | 'silent' | 'active';

function deriveMeterState(args: {
    disabled: boolean;
    isRecording: boolean;
    sample: LevelMeterSample | null;
}): MeterState {
    if (args.disabled) return 'off';
    if (!args.isRecording) return 'idle';
    if (!args.sample) return 'awaiting';
    if (!Number.isFinite(args.sample.rms_dbfs)) return 'silent';
    if (args.sample.rms_dbfs <= SILENCE_DBFS_THRESHOLD) return 'silent';
    return 'active';
}

export function LedMeter(props: {
    icon: ReactNode;
    label: string;
    accentClassName: string;
    variant: 'system' | 'mic';
    sample: LevelMeterSample | null;
    isRecording: boolean;
    warningLabel?: string;
    gainDb: number;
    onChangeGainDb: (next: number) => void;
    disabled?: boolean;
}) {
    const segments = 16;
    const rmsLevel01 = normalizeDbfs(props.sample?.rms_dbfs ?? -120);
    const peakLevel01 = normalizeDbfs(props.sample?.peak_dbfs ?? -120);
    const clamped = Math.max(0, Math.min(1, rmsLevel01));
    const lit = props.disabled ? 0 : Math.round(clamped * segments);

    const peakHoldRef = useRef<{ holdLevel01: number; untilMs: number }>({
        holdLevel01: 0,
        untilMs: 0,
    });
    const clipHoldRef = useRef<{ untilMs: number }>({ untilMs: 0 });

    if (props.disabled) {
        peakHoldRef.current.holdLevel01 = 0;
        peakHoldRef.current.untilMs = 0;
        clipHoldRef.current.untilMs = 0;
    } else {
        const nowMs = Date.now();
        const clip = (props.sample?.peak_dbfs ?? -120) >= -0.01;
        if (clip) {
            clipHoldRef.current.untilMs = nowMs + 2000;
        }

        if (peakLevel01 >= peakHoldRef.current.holdLevel01) {
            peakHoldRef.current.holdLevel01 = peakLevel01;
            peakHoldRef.current.untilMs = nowMs + 1500;
        } else if (nowMs >= peakHoldRef.current.untilMs) {
            peakHoldRef.current.holdLevel01 = peakLevel01;
            peakHoldRef.current.untilMs = nowMs + 250;
        }
    }

    const peakHoldLit = props.disabled
        ? 0
        : Math.round(Math.max(0, Math.min(1, peakHoldRef.current.holdLevel01)) * segments);
    const peakHoldIndex =
        peakHoldLit > 0 ? Math.min(segments - 1, Math.max(0, peakHoldLit - 1)) : null;

    const clipActive = props.disabled ? false : Date.now() < clipHoldRef.current.untilMs;

    const meterState = deriveMeterState({
        disabled: props.disabled ?? false,
        isRecording: props.isRecording,
        sample: props.sample,
    });

    return (
        <div className="flex-1 basis-[120px] min-w-0 flex flex-col items-center gap-3">
            <div className="relative flex-1 w-full rounded-xl border border-slate-800 bg-slate-900/60 p-2">
                {clipActive ? (
                    <div className="absolute -top-2 left-1/2 -translate-x-1/2 px-2 py-0.5 rounded-full bg-rose-500/20 border border-rose-400/30">
                        <span className="text-[9px] font-black uppercase tracking-[0.15em] text-rose-300">
                            Clip
                        </span>
                    </div>
                ) : null}

                <div className="h-full flex items-stretch gap-2">
                    <div className="shrink-0">
                        <GainControl
                            variant={props.variant}
                            disabled={props.disabled}
                            gainDb={props.gainDb}
                            onChangeGainDb={props.onChangeGainDb}
                            orientation="vertical"
                        />
                    </div>

                    <div className="flex-1 min-h-0 flex flex-col-reverse gap-0.5">
                        {Array.from({ length: segments }).map((_, i) => {
                            const on = i < lit;
                            const isPeakHold = peakHoldIndex !== null && i === peakHoldIndex;
                            return (
                                <div
                                    // biome-ignore lint/suspicious/noArrayIndexKey: fixed-length static segment list, index is the identity
                                    key={i}
                                    className={cx(
                                        'flex-1 min-h-1.5 w-full rounded-sm',
                                        on
                                            ? segmentClass(i, segments, props.variant)
                                            : 'bg-slate-800',
                                        isPeakHold && 'outline outline-1 outline-white/40',
                                        props.disabled && 'opacity-40',
                                    )}
                                />
                            );
                        })}
                    </div>
                </div>
            </div>

            <div className="text-center">
                <div className={cx('flex justify-center', props.accentClassName)}>{props.icon}</div>
                <div className="text-[9px] font-black uppercase text-slate-500 leading-tight">
                    {props.label}
                </div>
                {props.warningLabel ? (
                    <div className="mt-1 inline-flex items-center justify-center rounded-full border border-amber-200/20 bg-amber-300/10 px-2 py-0.5">
                        <span className="text-[9px] font-black uppercase tracking-[0.18em] text-amber-200">
                            {props.warningLabel}
                        </span>
                    </div>
                ) : null}
                <div className="mt-1 text-[10px] font-mono tabular-nums leading-tight">
                    <MeterStateLabel state={meterState} sample={props.sample} />
                </div>
            </div>
        </div>
    );
}
