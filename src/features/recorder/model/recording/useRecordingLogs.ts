import { recordingClearLogs, recordingGetLogs } from '@/shared/api';
import { useBackendLogs } from '@/shared/hooks/useBackendLogs';

export function useRecordingLogs(appendUiError: (message: string) => void) {
    return useBackendLogs(appendUiError, {
        eventName: 'qaptar://recording-log',
        getLogs: recordingGetLogs,
        clearLogs: recordingClearLogs,
    });
}
