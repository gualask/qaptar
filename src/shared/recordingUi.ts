import type { CaptureMode, RecordingState } from '@/types';

export function isStartDisabled(args: {
    isWindows: boolean;
    captureMode: CaptureMode;
    recordingState: RecordingState | null;
}) {
    const { isWindows, captureMode, recordingState } = args;
    if (
        recordingState?.type === 'Recording' ||
        recordingState?.type === 'Starting' ||
        recordingState?.type === 'Stopping'
    )
        return true;

    if (!isWindows) return false;
    if (captureMode.type !== 'App') return false;

    // Per-app selection is handled on Start via an overlay modal.
    return false;
}
