import type { ChunkUiStatus, RunListItem } from '@/features/transcription/model/transcriptionTypes';
import { splitPathForDisplay } from '@/shared/pathDisplay';
import type { TranscriptionChunkEvent, TranscriptionProgress, TranscriptionState } from '@/types';
import type { TranscriptionChunkListItem } from './TranscriptionChunkList';
import type { RunStatusTone, TranscriptionRunOption } from './TranscriptionRunBar';

function normalizeChunkStatus(status: string): ChunkUiStatus {
    const normalized = status.trim().toLowerCase();
    if (normalized === 'done' || normalized === 'error' || normalized === 'pending') {
        return normalized;
    }
    return 'pending';
}

export function effectiveProgress(
    state: TranscriptionState | null,
    progress: TranscriptionProgress | null,
) {
    if (state?.type === 'Running') return progress ?? state.progress;
    return null;
}

export function buildRunOptions(runs: RunListItem[]): TranscriptionRunOption[] {
    return runs.map((run) => {
        const display = splitPathForDisplay(run.runStatePath, run.runStatePath);
        return {
            id: run.runStatePath,
            label: display.name,
            sublabel: display.parent,
        };
    });
}

export function mergeChunks(
    runChunks: Array<{ index: number; status: ChunkUiStatus; text: string; error: string | null }>,
    liveChunks: TranscriptionChunkEvent[],
): TranscriptionChunkListItem[] {
    const byIndex = new Map<number, TranscriptionChunkListItem>();

    for (const chunk of runChunks) {
        byIndex.set(chunk.index, {
            index: chunk.index,
            status: chunk.status,
            text: chunk.text,
            error: chunk.error,
        });
    }

    for (const chunk of liveChunks) {
        const existing = byIndex.get(chunk.chunk_index);
        const nextText = (chunk.text ?? '').trim().length > 0 ? chunk.text : (existing?.text ?? '');
        byIndex.set(chunk.chunk_index, {
            index: chunk.chunk_index,
            status: normalizeChunkStatus(String(chunk.status)),
            text: nextText,
            error: chunk.error ?? existing?.error ?? null,
        });
    }

    return [...byIndex.values()].sort((a, b) => a.index - b.index);
}

export function summarizeChunks(chunks: TranscriptionChunkListItem[]) {
    let done = 0;
    let pending = 0;
    let error = 0;

    for (const chunk of chunks) {
        if (chunk.status === 'done') done += 1;
        else if (chunk.status === 'error') error += 1;
        else pending += 1;
    }

    const total = chunks.length;
    const percent = total > 0 ? Math.round((done / total) * 100) : 0;
    return { total, done, pending, error, percent };
}

export function deriveRunStatus(args: {
    isRunning: boolean;
    hasSelectedRun: boolean;
    totalChunks: number;
    doneChunks: number;
    pendingChunks: number;
    errorChunks: number;
}): {
    label: string;
    tone: RunStatusTone;
} {
    if (args.isRunning) return { label: 'Processing chunks', tone: 'running' };
    if (!args.hasSelectedRun) return { label: 'No run selected', tone: 'idle' };
    if (args.pendingChunks > 0) return { label: 'Ready to resume', tone: 'idle' };
    if (args.errorChunks > 0) return { label: 'Completed with errors', tone: 'error' };
    if (args.totalChunks > 0 && args.doneChunks >= args.totalChunks)
        return { label: 'Completed', tone: 'done' };
    return { label: 'Run selected', tone: 'idle' };
}
