import { useCallback, useEffect, useRef, useState } from 'react';
import { TRANSCRIPTION_EVENTS } from '@/shared/api';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';
import type {
    ModelDownloadProgress,
    TranscriptionChunkEvent,
    TranscriptionProgress,
    TranscriptionState,
} from '@/types';
import { appendLiveChunk } from './transcriptionLogic';
import { LIVE_CHUNKS_LIMIT } from './transcriptionTypes';

export function useTranscriptionEvents() {
    const [state, setState] = useState<TranscriptionState | null>(null);
    const [progress, setProgress] = useState<TranscriptionProgress | null>(null);
    const [modelDownload, setModelDownload] = useState<ModelDownloadProgress | null>(null);
    const [liveChunks, setLiveChunks] = useState<TranscriptionChunkEvent[]>([]);
    const clearModelDownloadTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

    const clearModelDownloadTimer = useCallback(() => {
        if (clearModelDownloadTimerRef.current != null) {
            clearTimeout(clearModelDownloadTimerRef.current);
            clearModelDownloadTimerRef.current = null;
        }
    }, []);

    useEffect(() => {
        return () => {
            clearModelDownloadTimer();
        };
    }, [clearModelDownloadTimer]);

    useTauriEvent<TranscriptionState>(TRANSCRIPTION_EVENTS.state, (nextState) => {
        setState(nextState);
        if (nextState.type === 'Running') setProgress(nextState.progress);
        if (
            nextState.type === 'Completed' ||
            nextState.type === 'Cancelled' ||
            nextState.type === 'Error'
        ) {
            clearModelDownloadTimer();
            setModelDownload(null);
        }
    });

    useTauriEvent<TranscriptionProgress>(TRANSCRIPTION_EVENTS.progress, setProgress);
    useTauriEvent<ModelDownloadProgress>(TRANSCRIPTION_EVENTS.modelDownload, (nextDownload) => {
        clearModelDownloadTimer();
        setModelDownload(nextDownload);

        // Keep the "100%" state visible briefly, then hide it to avoid stale UI.
        if (nextDownload.done) {
            clearModelDownloadTimerRef.current = setTimeout(() => {
                setModelDownload(null);
                clearModelDownloadTimerRef.current = null;
            }, 1500);
        }
    });
    useTauriEvent<TranscriptionChunkEvent>(TRANSCRIPTION_EVENTS.chunk, (chunkEvent) => {
        setLiveChunks((current) => appendLiveChunk(current, chunkEvent, LIVE_CHUNKS_LIMIT));
    });

    const clearLiveChunks = useCallback(() => {
        setLiveChunks([]);
    }, []);

    return {
        state,
        progress,
        modelDownload,
        liveChunks,
        setState,
        clearLiveChunks,
    };
}
