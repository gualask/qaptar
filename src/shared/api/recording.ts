import { invoke } from '@tauri-apps/api/core';

import type { AudioProfileId, CaptureMode, LogEntry, MicModeId, RecordingState } from '@/types';

export const RECORDING_EVENTS = {
    state: 'qaptar://recording-state',
    log: 'qaptar://recording-log',
    logsSnapshot: 'qaptar://recording-logs-snapshot',
} as const;

export function recordingGetState() {
    return invoke<RecordingState>('recording_get_state');
}

export function recordingGetLogs() {
    return invoke<LogEntry[]>('recording_get_logs');
}

export function recordingSubscribeState() {
    return invoke<void>('recording_subscribe_state');
}

export function recordingSubscribeLogs() {
    return invoke<void>('recording_subscribe_logs');
}

export function recordingSetMeterEnabled(enabled: boolean) {
    return invoke('recording_set_meter_enabled', { enabled });
}

export function recordingSetGainsDb(renderGainDb: number, micGainDb: number) {
    return invoke('recording_set_gains_db', { renderGainDb, micGainDb });
}

export function recordingSetDebugLogEnabled(enabled: boolean) {
    return invoke('recording_set_debug_log_enabled', { enabled });
}

export function recordingClearLogs() {
    return invoke('recording_clear_logs');
}

export function recordingReset() {
    return invoke('recording_reset');
}

export function recordingStart(args: {
    profile: AudioProfileId;
    mode: CaptureMode;
    micMode: MicModeId;
    filestamp: string;
    outDir: string | null;
    renderDeviceId: string | null;
}) {
    return invoke<string>('recording_start', {
        args: {
            profile: args.profile,
            mode: args.mode,
            mic_mode: args.micMode,
            filestamp: args.filestamp,
            out_dir: args.outDir,
            render_device_id: args.renderDeviceId,
        },
    });
}

export function recordingStop() {
    return invoke('recording_stop');
}
