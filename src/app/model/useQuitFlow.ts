import { getCurrentWindow } from '@tauri-apps/api/window';
import { useCallback, useEffect, useState } from 'react';

import { APP_EVENTS, appQuit } from '@/shared/api';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';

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

    const [quitOpen, setQuitOpen] = useState(false);
    const [quitPending, setQuitPending] = useState(false);

    useTauriEvent(APP_EVENTS.quitRequested, () => {
        if (!appBusy) {
            void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
            return;
        }
        setQuitOpen(true);
    });

    useEffect(() => {
        if (!quitPending) return;
        if (appBusy) return;
        void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
    }, [appendUiError, appBusy, quitPending]);

    const requestQuit = useCallback(() => {
        if (appBusy) {
            setQuitOpen(true);
            return;
        }
        void appQuit().catch((e) => appendUiError(`quit failed: ${String(e)}`));
    }, [appBusy, appendUiError]);

    const cancelAndQuit = useCallback(() => {
        setQuitPending(true);
        setQuitOpen(true);
        if (recordingBusy) void stopRecording();
        if (transcriptionBusy) void cancelTranscription();
    }, [cancelTranscription, recordingBusy, stopRecording, transcriptionBusy]);

    const keepRunning = useCallback(() => {
        setQuitOpen(false);
        setQuitPending(false);
        const win = getCurrentWindow();
        void win.hide().catch(() => {});
    }, []);

    return {
        requestQuit,
        quitDialog: {
            open: quitOpen,
            quitting: quitPending,
            busy: {
                recording: recordingBusy,
                transcription: transcriptionBusy,
            },
            actions: {
                cancelAndQuit,
                keepRunning,
                close: () => setQuitOpen(false),
            },
        },
    };
}
