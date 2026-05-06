import { METER_MAX_POINTS } from '@/shared/meter';

export type MeterHistory = { output: number[]; mic: number[] };

function clamp01(v: number) {
    return Math.max(0, Math.min(1, v));
}

function sampleAt(values: number[], colIndex: number, cols: number) {
    if (values.length === 0) return 0;
    if (cols === 1) return values[values.length - 1] ?? 0;
    const t = colIndex / (cols - 1);
    const idx = Math.round((values.length - 1) * t);
    return values[idx] ?? 0;
}

export function drawLevelsCanvas(args: {
    canvas: HTMLCanvasElement;
    size: { w: number; h: number };
    history: MeterHistory;
    showMic: boolean;
}) {
    const { canvas, size, history, showMic } = args;
    if (!size.w || !size.h) return;

    const cssWidth = size.w;
    const cssHeight = size.h;
    const dpr = window.devicePixelRatio || 1;

    canvas.style.width = `${cssWidth}px`;
    canvas.style.height = `${cssHeight}px`;
    canvas.width = Math.round(cssWidth * dpr);
    canvas.height = Math.round(cssHeight * dpr);

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.save();
    ctx.scale(dpr, dpr);

    ctx.clearRect(0, 0, cssWidth, cssHeight);

    const pad = 10;
    const w = cssWidth - pad * 2;
    const h = cssHeight - pad * 2;

    ctx.fillStyle = 'rgba(2, 6, 23, 0.45)'; // slate-950
    ctx.fillRect(pad, pad, w, h);

    ctx.strokeStyle = 'rgba(255,255,255,0.08)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.rect(pad + 0.5, pad + 0.5, w - 1, h - 1);
    ctx.stroke();

    const barW = 2;
    const gap = 1;
    const cols = Math.max(1, Math.min(METER_MAX_POINTS, Math.floor(w / (barW + gap))));

    const yBottom = pad + h;

    ctx.strokeStyle = 'rgba(255,255,255,0.06)';
    ctx.beginPath();
    ctx.moveTo(pad, yBottom + 0.5);
    ctx.lineTo(pad + w, yBottom + 0.5);
    ctx.stroke();

    const outputColor = 'rgba(16,185,129,0.85)';
    const micColor = 'rgba(168,85,247,0.85)';

    for (let i = 0; i < cols; i += 1) {
        const outV = clamp01(sampleAt(history.output, i, cols));
        const micV = showMic ? clamp01(sampleAt(history.mic, i, cols)) : 0;

        const maxV = Math.max(outV, micV);
        if (maxV <= 0) continue;

        const x = pad + i * (barW + gap);
        const totalH = Math.max(1, Math.round(maxV * h));
        const yTop = yBottom - totalH;

        if (outV > 0 && micV > 0) {
            const sum = outV + micV;
            const micH = Math.max(1, Math.round((micV / sum) * totalH));
            const outH = Math.max(1, totalH - micH);

            ctx.fillStyle = micColor;
            ctx.fillRect(x, yBottom - micH, barW, micH);

            ctx.fillStyle = outputColor;
            ctx.fillRect(x, yTop, barW, outH);
        } else if (outV > 0) {
            ctx.fillStyle = outputColor;
            ctx.fillRect(x, yTop, barW, totalH);
        } else if (micV > 0) {
            ctx.fillStyle = micColor;
            ctx.fillRect(x, yTop, barW, totalH);
        }
    }

    ctx.restore();
}
