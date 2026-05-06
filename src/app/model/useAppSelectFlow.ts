import { useCallback, useState } from 'react';

import type { AppSelector, CaptureMode, RecordingState } from '@/types';

export function useAppSelectFlow(params: {
    recordingState: RecordingState | null;
    startRecordingWithMode: (mode: CaptureMode) => Promise<void>;
    stopRecording: () => Promise<void>;
}) {
    const { recordingState, startRecordingWithMode, stopRecording } = params;
    const [open, setOpen] = useState(false);

    const onStart = useCallback(
        async (selection: AppSelector) => {
            await startRecordingWithMode({ type: 'App', selected_app: selection });
        },
        [startRecordingWithMode],
    );

    return {
        openModal: () => setOpen(true),
        appSelectModal: {
            open,
            recordingState,
            onClose: () => setOpen(false),
            onStart,
            onCancel: () => void stopRecording(),
        },
    };
}
