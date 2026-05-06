import { useCallback } from 'react';

import { recordingReset } from '@/shared/api';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { useRecordingLogs } from './recording/useRecordingLogs';
import { useRecordingState } from './recording/useRecordingState';
import { useRecordingTools } from './recording/useRecordingTools';

export function useRecording(appendUiError: (message: string) => void) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const state = useRecordingState(appendUiError);
    const logs = useRecordingLogs(appendUiError);
    const tools = useRecordingTools(appendUiError);

    const resetRecording = useCallback(async () => {
        if (!(await safeInvoke('recording_reset', recordingReset))) return;
        await state.refreshState();
        await logs.loadLogs();
    }, [logs, safeInvoke, state]);

    return {
        recordingState: state.recordingState,
        backendLogs: logs.backendLogs,
        clearLogs: logs.clearLogs,
        resetRecording,
        startRecording: state.start,
        stopRecording: state.stop,
        repairWav: tools.repairWav,
    };
}
