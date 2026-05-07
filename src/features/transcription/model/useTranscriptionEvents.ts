import { useCallback, useEffect, useReducer, useRef } from 'react';
import { TRANSCRIPTION_EVENTS, transcriptionSubscribeState } from '@/shared/api';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';
import type {
    ModelDownloadProgress,
    TranscriptionChunkEvent,
    TranscriptionProgress,
    TranscriptionState,
} from '@/types';
import { appendLiveChunk } from './transcriptionLogic';
import { LIVE_CHUNKS_LIMIT } from './transcriptionTypes';

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type EventsState = {
    state: TranscriptionState | null;
    progress: TranscriptionProgress | null;
    modelDownload: ModelDownloadProgress | null;
    liveChunks: TranscriptionChunkEvent[];
};

type EventsAction =
    | { type: 'state'; payload: TranscriptionState }
    | { type: 'progress'; payload: TranscriptionProgress }
    | { type: 'modelDownload'; payload: ModelDownloadProgress | null }
    | { type: 'chunk'; payload: TranscriptionChunkEvent }
    | { type: 'clearLiveChunks' };

const INITIAL_STATE: EventsState = {
    state: null,
    progress: null,
    modelDownload: null,
    liveChunks: [],
};

function reducer(state: EventsState, action: EventsAction): EventsState {
    switch (action.type) {
        case 'state': {
            const next = action.payload;
            const isTerminal =
                next.type === 'Completed' || next.type === 'Cancelled' || next.type === 'Error';
            return {
                ...state,
                state: next,
                progress: next.type === 'Running' ? next.progress : state.progress,
                modelDownload: isTerminal ? null : state.modelDownload,
            };
        }
        case 'progress':
            return { ...state, progress: action.payload };
        case 'modelDownload':
            return { ...state, modelDownload: action.payload };
        case 'chunk':
            return {
                ...state,
                liveChunks: appendLiveChunk(state.liveChunks, action.payload, LIVE_CHUNKS_LIMIT),
            };
        case 'clearLiveChunks':
            return { ...state, liveChunks: [] };
    }
}

export function useTranscriptionEvents(safeInvoke: SafeInvoke) {
    const [{ state, progress, modelDownload, liveChunks }, dispatch] = useReducer(
        reducer,
        INITIAL_STATE,
    );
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

    const subscribeState = useCallback(() => {
        void safeInvoke('transcription_subscribe_state', transcriptionSubscribeState);
    }, [safeInvoke]);

    useTauriEvent<TranscriptionState>(
        TRANSCRIPTION_EVENTS.state,
        (nextState) => {
            const isTerminal =
                nextState.type === 'Completed' ||
                nextState.type === 'Cancelled' ||
                nextState.type === 'Error';
            if (isTerminal) clearModelDownloadTimer();
            dispatch({ type: 'state', payload: nextState });
        },
        true,
        subscribeState,
    );

    useTauriEvent<TranscriptionProgress>(TRANSCRIPTION_EVENTS.progress, (payload) =>
        dispatch({ type: 'progress', payload }),
    );
    useTauriEvent<ModelDownloadProgress>(TRANSCRIPTION_EVENTS.modelDownload, (nextDownload) => {
        clearModelDownloadTimer();
        dispatch({ type: 'modelDownload', payload: nextDownload });

        // Keep the "100%" state visible briefly, then hide it to avoid stale UI.
        if (nextDownload.done) {
            clearModelDownloadTimerRef.current = setTimeout(() => {
                dispatch({ type: 'modelDownload', payload: null });
                clearModelDownloadTimerRef.current = null;
            }, 1500);
        }
    });
    useTauriEvent<TranscriptionChunkEvent>(TRANSCRIPTION_EVENTS.chunk, (payload) =>
        dispatch({ type: 'chunk', payload }),
    );

    const clearLiveChunks = useCallback(() => {
        dispatch({ type: 'clearLiveChunks' });
    }, []);

    return {
        state,
        progress,
        modelDownload,
        liveChunks,
        clearLiveChunks,
    };
}
