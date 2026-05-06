import { useEffect, useMemo, useRef, useState } from 'react';

import type { ModelDownloadProgress } from '@/types';

type DownloadSample = {
    filename: string;
    currentSize: number;
    tsMs: number;
};

const SPEED_SMOOTH_PREV = 0.65;
const SPEED_SMOOTH_NEXT = 0.35;
const SPEED_EMIT_EVERY_MS = 400;

export type ModelDownloadStats = {
    downloadedLabel: string;
    speedLabel: string;
    etaLabel: string;
};

function formatBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let value = bytes;
    let unitIdx = 0;
    while (value >= 1024 && unitIdx < units.length - 1) {
        value /= 1024;
        unitIdx += 1;
    }
    const decimals = value >= 100 || unitIdx === 0 ? 0 : 1;
    return `${value.toFixed(decimals)} ${units[unitIdx]}`;
}

function formatEta(seconds: number | null): string {
    if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) return '—';
    const total = Math.ceil(seconds);
    if (total < 60) return `${total}s`;
    const m = Math.floor(total / 60);
    const s = total % 60;
    if (m < 60) return `${m}m ${s}s`;
    const h = Math.floor(m / 60);
    const remM = m % 60;
    return `${h}h ${remM}m`;
}

export function useModelDownloadStats(
    modelDownload: ModelDownloadProgress | null,
): ModelDownloadStats | null {
    const [speedBytesPerSec, setSpeedBytesPerSec] = useState<number | null>(null);
    const sampleRef = useRef<DownloadSample | null>(null);
    const smoothedSpeedRef = useRef<number | null>(null);
    const lastSpeedEmitTsRef = useRef<number>(0);

    useEffect(() => {
        if (!modelDownload) {
            sampleRef.current = null;
            smoothedSpeedRef.current = null;
            lastSpeedEmitTsRef.current = 0;
            setSpeedBytesPerSec(null);
            return;
        }

        const nowMs = Date.now();
        const prev = sampleRef.current;

        if (
            prev == null ||
            prev.filename !== modelDownload.filename ||
            modelDownload.current_size < prev.currentSize
        ) {
            sampleRef.current = {
                filename: modelDownload.filename,
                currentSize: modelDownload.current_size,
                tsMs: nowMs,
            };
            smoothedSpeedRef.current = null;
            lastSpeedEmitTsRef.current = 0;
            setSpeedBytesPerSec(null);
            return;
        }

        const deltaBytes = modelDownload.current_size - prev.currentSize;
        const deltaMs = nowMs - prev.tsMs;
        sampleRef.current = {
            filename: modelDownload.filename,
            currentSize: modelDownload.current_size,
            tsMs: nowMs,
        };

        if (deltaBytes > 0 && deltaMs > 0) {
            const instantSpeed = (deltaBytes * 1000) / deltaMs;
            const currentSmoothed = smoothedSpeedRef.current;
            const nextSmoothed =
                currentSmoothed == null
                    ? instantSpeed
                    : currentSmoothed * SPEED_SMOOTH_PREV + instantSpeed * SPEED_SMOOTH_NEXT;
            smoothedSpeedRef.current = nextSmoothed;

            const elapsedSinceEmit = nowMs - lastSpeedEmitTsRef.current;
            if (
                lastSpeedEmitTsRef.current === 0 ||
                elapsedSinceEmit >= SPEED_EMIT_EVERY_MS ||
                modelDownload.done
            ) {
                setSpeedBytesPerSec(nextSmoothed);
                lastSpeedEmitTsRef.current = nowMs;
            }
        }
    }, [modelDownload]);

    return useMemo(() => {
        if (!modelDownload) {
            return null;
        }

        const downloadedLabel =
            modelDownload.total_size > 0
                ? `${formatBytes(modelDownload.current_size)} / ${formatBytes(modelDownload.total_size)}`
                : formatBytes(modelDownload.current_size);

        const speedLabel =
            speedBytesPerSec != null && speedBytesPerSec > 0
                ? `${formatBytes(speedBytesPerSec)}/s`
                : '—';

        const etaSeconds =
            modelDownload.total_size > 0 &&
            speedBytesPerSec != null &&
            speedBytesPerSec > 0 &&
            modelDownload.current_size < modelDownload.total_size
                ? (modelDownload.total_size - modelDownload.current_size) / speedBytesPerSec
                : null;

        return {
            downloadedLabel,
            speedLabel,
            etaLabel: formatEta(etaSeconds),
        };
    }, [modelDownload, speedBytesPerSec]);
}
