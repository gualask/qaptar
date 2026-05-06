import type { RecorderScreenData } from '@/features/recorder/ui/RecorderScreen';
import type { LogEntry } from '@/types';
import type { LevelMetersModel, RecordingModel, RenderDevicesModel } from './types';

export function buildRecorderScreenData(params: {
    recording: RecordingModel;
    levelMeters: LevelMetersModel;
    logs: LogEntry[];
    micLow: boolean;
    renderDevices: RenderDevicesModel;
}): RecorderScreenData {
    const { recording, levelMeters, logs, micLow, renderDevices } = params;
    return {
        recordingState: recording.recordingState,
        outputMeterSample: levelMeters.outputSample,
        micMeterSample: levelMeters.micSample,
        meterHistoryRef: levelMeters.historyRef,
        meterHistoryVersion: levelMeters.historyVersion,
        logs,
        micLow,
        renderDevices: renderDevices.devices,
    };
}
