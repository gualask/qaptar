import type { TranscriptionChunkEvent } from '@/types';

import type { TranscriptionConfigDraft } from './transcriptionTypes';

export function appendLiveChunk(
    current: TranscriptionChunkEvent[],
    nextChunk: TranscriptionChunkEvent,
    limit: number,
): TranscriptionChunkEvent[] {
    const next = current.filter((chunk) => chunk.chunk_index !== nextChunk.chunk_index);
    const insertAt = next.findIndex((chunk) => chunk.chunk_index < nextChunk.chunk_index);
    if (insertAt === -1) {
        next.push(nextChunk);
    } else {
        next.splice(insertAt, 0, nextChunk);
    }
    if (next.length > limit) {
        return next.slice(0, limit);
    }
    return next;
}

export function canStartTranscription(
    isRunning: boolean,
    draft: TranscriptionConfigDraft,
): boolean {
    return !isRunning && draft.wavPath != null && draft.modelRepoId.trim().length > 0;
}
