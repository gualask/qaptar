import { useCallback, useRef, useState } from 'react';
import {
    RECORDING_EVENTS,
    recordingForceStop,
    recordingStart,
    recordingStop,
    recordingSubscribeState,
} from '@/shared/api';
import { filestampLocal } from '@/shared/filestamp';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';
import type { AudioProfileId, CaptureMode, MicModeId, RecordingState } from '@/types';

export function useRecordingState(appendUiError: (message: string) => void) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const [recordingState, setRecordingState] = useState<RecordingState | null>(null);
    const recordingStateRef = useRef<RecordingState | null>(null);
    recordingStateRef.current = recordingState;
    const startInFlightRef = useRef(false);

    const subscribe = useCallback(() => {
        void safeInvoke('recording_subscribe_state', recordingSubscribeState);
    }, [safeInvoke]);

    useTauriEvent<RecordingState>(RECORDING_EVENTS.state, setRecordingState, true, subscribe);

    const start = useCallback(
        async (args: {
            profile: AudioProfileId;
            mode: CaptureMode;
            micMode: MicModeId;
            outDir: string | null;
            renderDeviceId: string | null;
        }) => {
            if (startInFlightRef.current) return;
            const stateType = recordingStateRef.current?.type;
            if (stateType === 'Starting' || stateType === 'Recording' || stateType === 'Stopping')
                return;

            startInFlightRef.current = true;
            try {
                await safeInvoke('recording_start', () =>
                    recordingStart({ ...args, filestamp: filestampLocal() }),
                );
            } finally {
                startInFlightRef.current = false;
            }
        },
        [safeInvoke],
    );

    const stop = useCallback(async () => {
        await safeInvoke('recording_stop', recordingStop);
    }, [safeInvoke]);

    const forceStop = useCallback(async () => {
        await safeInvoke('recording_force_stop', recordingForceStop);
    }, [safeInvoke]);

    return { recordingState, start, stop, forceStop };
}
