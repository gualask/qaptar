import { type RefObject, useEffect, useRef } from 'react';

import type { MicModeId } from '@/types';
import { drawLevelsCanvas, type MeterHistory } from './drawLevelsCanvas';
import { useResizeObserverSize } from './useResizeObserverSize';

export function LevelsRow(props: {
    isRecording: boolean;
    micMode: MicModeId;
    historyRef: RefObject<{ output: number[]; mic: number[] }>;
    historyVersion: number;
}) {
    const containerRef = useRef<HTMLDivElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const canvasSize = useResizeObserverSize(containerRef, { minW: 240, minH: 120 });

    useEffect(() => {
        try {
            const canvas = canvasRef.current;
            if (!canvas) return;
            if (!canvasSize.w || !canvasSize.h) return;
            const history: MeterHistory = props.historyRef.current ?? { output: [], mic: [] };
            drawLevelsCanvas({
                canvas,
                size: canvasSize,
                history,
                showMic: props.micMode !== 'off',
            });
        } catch {
            // Do not crash the whole UI if canvas rendering fails in a specific WebView build.
        }
    }, [props.historyRef, props.micMode, canvasSize]);

    return (
        <div className="h-full min-h-0 flex flex-col gap-2">
            <div ref={containerRef} className="relative flex-1 min-h-0 w-full">
                <canvas ref={canvasRef} className="block w-full" />
                {!props.isRecording ? (
                    <div className="absolute inset-0 flex items-center justify-center">
                        <div className="rounded-xl bg-slate-950/70 border border-white/10 px-3 py-2 text-xs text-slate-300">
                            Start recording to see live levels
                        </div>
                    </div>
                ) : null}
            </div>
            <div className="shrink-0 flex justify-between font-mono text-[10px] text-slate-600 px-1">
                <span>-30s</span>
                <span>-20s</span>
                <span>-10s</span>
                <span>-5s</span>
                <span className="text-emerald-300 font-bold">LIVE</span>
            </div>
        </div>
    );
}
