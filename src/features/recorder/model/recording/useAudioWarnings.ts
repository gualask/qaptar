import { useEffect, useMemo, useRef, useState } from 'react';
import type { ToastLevel } from '@/shared/hooks/useToasts';
import type { LevelMeterSample, MicModeId, RecordingState } from '@/types';

type WarningKey = 'system_clip' | 'mic_clip' | 'mic_low';

function isRecording(state: RecordingState | null) {
    return state?.type === 'Recording';
}

function isClip(sample: LevelMeterSample | null) {
    if (!sample) return false;
    return sample.peak_dbfs >= -0.01;
}

export type MeterWarnings = {
    micLow: boolean;
};

export function useAudioWarnings(opts: {
    recordingState: RecordingState | null;
    micMode: MicModeId;
    outputSample: LevelMeterSample | null;
    micSample: LevelMeterSample | null;
    emit: (level: ToastLevel, message: string) => void;
    appendWarnLog: (message: string) => void;
}) {
    const emit = opts.emit;
    const appendWarnLog = opts.appendWarnLog;
    const recording = isRecording(opts.recordingState);
    const outputClip = useMemo(() => isClip(opts.outputSample), [opts.outputSample]);
    const micClip = useMemo(() => isClip(opts.micSample), [opts.micSample]);

    const [micLow, setMicLow] = useState(false);
    const micLowSinceRef = useRef<number | null>(null);

    const lastWarnAtRef = useRef<Record<WarningKey, number>>({
        system_clip: 0,
        mic_clip: 0,
        mic_low: 0,
    });
    const prevRef = useRef<{ outputClip: boolean; micClip: boolean; micLow: boolean }>({
        outputClip: false,
        micClip: false,
        micLow: false,
    });

    useEffect(() => {
        if (recording) return;
        lastWarnAtRef.current = { system_clip: 0, mic_clip: 0, mic_low: 0 };
        prevRef.current = { outputClip: false, micClip: false, micLow: false };
    }, [recording]);

    useEffect(() => {
        if (!recording) {
            micLowSinceRef.current = null;
            setMicLow(false);
            return;
        }

        if (opts.micMode !== 'on') {
            micLowSinceRef.current = null;
            setMicLow(false);
            return;
        }

        const rms = opts.micSample?.rms_dbfs ?? -120;
        const tooLow = rms <= -45;
        const now = Date.now();

        if (tooLow) {
            if (micLowSinceRef.current == null) micLowSinceRef.current = now;
            const active = now - micLowSinceRef.current >= 2000;
            setMicLow(active);
            return;
        }

        micLowSinceRef.current = null;
        setMicLow(false);
    }, [recording, opts.micMode, opts.micSample]);

    useEffect(() => {
        const prev = prevRef.current;
        const now = Date.now();

        const maybeEmit = (key: WarningKey, message: string) => {
            const cooldownMs = key === 'mic_low' ? 25000 : 12000;
            if (now - lastWarnAtRef.current[key] < cooldownMs) return;
            lastWarnAtRef.current[key] = now;
            appendWarnLog(message);
            emit('warn', message);
        };

        if (!prev.outputClip && outputClip) {
            maybeEmit('system_clip', 'System is clipping — lower system volume or System gain.');
        }
        if (!prev.micClip && micClip) {
            maybeEmit('mic_clip', 'Mic is clipping — lower mic input volume or Mic gain.');
        }
        if (!prev.micLow && micLow) {
            maybeEmit('mic_low', 'Mic level is very low — raise input volume or Mic gain.');
        }

        prevRef.current = { outputClip, micClip, micLow };
    }, [appendWarnLog, emit, outputClip, micClip, micLow]);

    return { warnings: { micLow } satisfies MeterWarnings };
}
