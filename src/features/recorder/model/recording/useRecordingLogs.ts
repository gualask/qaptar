import { RECORDING_EVENTS, recordingClearLogs, recordingSubscribeLogs } from '@/shared/api';
import { useBackendLogs } from '@/shared/hooks/useBackendLogs';

export function useRecordingLogs(appendUiError: (message: string) => void) {
    return useBackendLogs(appendUiError, {
        eventName: RECORDING_EVENTS.log,
        snapshotEventName: RECORDING_EVENTS.logsSnapshot,
        subscribe: recordingSubscribeLogs,
        clearLogs: recordingClearLogs,
    });
}
