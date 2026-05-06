import { useEffect, useMemo, useState } from 'react';

function pad2(n: number) {
    return String(n).padStart(2, '0');
}

function formatHms(ms: number) {
    const total = Math.max(0, Math.floor(ms / 1000));
    const s = total % 60;
    const m = Math.floor(total / 60) % 60;
    const h = Math.floor(total / 3600);
    return `${pad2(h)}:${pad2(m)}:${pad2(s)}`;
}

export function useRecordingTimer(isRecording: boolean) {
    const [startedAtMs, setStartedAtMs] = useState<number | null>(null);
    const [nowMs, setNowMs] = useState(() => Date.now());

    useEffect(() => {
        if (isRecording) setStartedAtMs((prev) => prev ?? Date.now());
        else setStartedAtMs(null);
    }, [isRecording]);

    useEffect(() => {
        if (!isRecording) return;
        const id = window.setInterval(() => setNowMs(Date.now()), 250);
        return () => window.clearInterval(id);
    }, [isRecording]);

    return useMemo(() => {
        const elapsedMs = isRecording && startedAtMs != null ? Math.max(0, nowMs - startedAtMs) : 0;
        return {
            startedAtMs,
            elapsedMs,
            label: formatHms(elapsedMs),
        };
    }, [isRecording, nowMs, startedAtMs]);
}
