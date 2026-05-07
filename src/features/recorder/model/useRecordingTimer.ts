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

export function useRecordingTimer(startedAtMs: number | null) {
    const [nowMs, setNowMs] = useState(() => Date.now());

    useEffect(() => {
        if (startedAtMs == null) return;
        const id = window.setInterval(() => setNowMs(Date.now()), 250);
        return () => window.clearInterval(id);
    }, [startedAtMs]);

    return useMemo(() => {
        const elapsedMs = startedAtMs == null ? 0 : Math.max(0, nowMs - startedAtMs);
        return {
            startedAtMs,
            elapsedMs,
            label: formatHms(elapsedMs),
        };
    }, [nowMs, startedAtMs]);
}
