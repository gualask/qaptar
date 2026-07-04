import type { RefObject } from 'react';
import type {
    AudioProfileId,
    CaptureMode,
    LevelMeterSample,
    LogEntry,
    MicModeId,
    RecordingState,
    RenderDeviceInfo,
} from '@/types';
import { RecorderMainPanels } from './recorder/RecorderMainPanels';
import { RecorderWorkspaceHeader } from './recorder/RecorderWorkspaceHeader';

export type RecorderScreenSettings = {
    isWindows: boolean;
    profile: AudioProfileId;
    micMode: MicModeId;
    renderGainDb: number;
    micGainDb: number;
    renderDeviceId: string | null;
    captureMode: CaptureMode;
    outputDir: string;
    effectiveOutputDir: string;
    outputDirResolveError: string;
    debugLogEnabled: boolean;
};

export type RecorderScreenData = {
    recordingState: RecordingState | null;
    outputMeterSample: LevelMeterSample | null;
    micMeterSample: LevelMeterSample | null;
    meterHistoryRef: RefObject<{ output: number[]; mic: number[] }>;
    meterHistoryVersion: number;
    logs: LogEntry[];
    micLow: boolean;
    renderDevices: RenderDeviceInfo[];
};

export type RecorderScreenActions = {
    onClearLogs: () => void;
    onChangeProfile: (next: AudioProfileId) => void;
    onChangeMicMode: (next: MicModeId) => void;
    onChangeCaptureMode: (next: CaptureMode) => void;
    onChangeGainsDb: (next: { renderGainDb: number; micGainDb: number }) => void;
    onChangeRenderDeviceId: (next: string | null) => void;
    onChooseOutputDir: () => void;
    onOpenOutputDir: () => void;
    onToggleDebugLog: (enabled: boolean) => void;
    onStart: () => void;
    onStop: () => void;
    onForceStop: () => void;
    onRepairWav: () => void;
    onResetRecording: () => void;
};

export function RecorderMain(props: {
    settings: RecorderScreenSettings;
    data: RecorderScreenData;
    actions: RecorderScreenActions;
}) {
    return (
        <>
            <RecorderWorkspaceHeader
                settings={props.settings}
                data={props.data}
                actions={props.actions}
            />
            <RecorderMainPanels
                settings={props.settings}
                data={props.data}
                actions={props.actions}
            />
        </>
    );
}
