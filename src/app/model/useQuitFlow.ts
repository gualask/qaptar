import { getCurrentWindow } from '@tauri-apps/api/window';
import { useCallback, useEffect, useReducer } from 'react';

import { APP_EVENTS, appQuit } from '@/shared/api';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';

type QuitPhase = 'idle' | 'confirming' | 'quitting';

type QuitAction = { type: 'requestQuit' } | { type: 'cancelAndQuit' } | { type: 'keepRunning' };

function reducer(_phase: QuitPhase, action: QuitAction): QuitPhase {
    switch (action.type) {
        case 'requestQuit':
            return 'confirming';
        case 'cancelAndQuit':
            return 'quitting';
        case 'keepRunning':
            return 'idle';
    }
}

export function useQuitFlow(params: {
    appBusy: boolean;
    recordingBusy: boolean;
    transcriptionBusy: boolean;
    appendUiError: (message: string) => void;
    stopRecording: () => Promise<void>;
    cancelTranscription: () => Promise<void>;
}) {
    const {
        appBusy,
        recordingBusy,
        transcriptionBusy,
        appendUiError,
        stopRecording,
        cancelTranscription,
    } = params;

    const [phase, dispatch] = useReducer(reducer, 'idle');

    useTauriEvent(APP_EVENTS.quitRequested, () => {
        if (!appBusy) {
            void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
            return;
        }
        dispatch({ type: 'requestQuit' });
    });

    useEffect(() => {
        if (phase !== 'quitting') return;
        if (appBusy) return;
        void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
    }, [appendUiError, appBusy, phase]);

    const requestQuit = useCallback(() => {
        if (appBusy) {
            dispatch({ type: 'requestQuit' });
            return;
        }
        void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
    }, [appBusy, appendUiError]);

    const cancelAndQuit = useCallback(() => {
        dispatch({ type: 'cancelAndQuit' });
        if (recordingBusy) void stopRecording();
        if (transcriptionBusy) void cancelTranscription();
    }, [cancelTranscription, recordingBusy, stopRecording, transcriptionBusy]);

    const keepRunning = useCallback(() => {
        dispatch({ type: 'keepRunning' });
        const win = getCurrentWindow();
        void win.hide().catch(() => {});
    }, []);

    return {
        requestQuit,
        quitDialog: {
            open: phase !== 'idle',
            quitting: phase === 'quitting',
            busy: {
                recording: recordingBusy,
                transcription: transcriptionBusy,
            },
            actions: {
                cancelAndQuit,
                keepRunning,
            },
        },
    };
}
