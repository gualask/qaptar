import type {
    RecorderScreenActions,
    RecorderScreenData,
    RecorderScreenSettings,
} from '@/features/recorder/ui/RecorderScreen';
import { isStartDisabled } from '@/shared/recordingUi';
import { useRecordingTimer } from './useRecordingTimer';

export function useRecorderWorkspaceHeaderModel(props: {
    settings: RecorderScreenSettings;
    data: RecorderScreenData;
    actions: RecorderScreenActions;
}) {
    const isRecording = props.data.recordingState?.type === 'Recording';
    const isStopping = props.data.recordingState?.type === 'Stopping';
    const isBusy =
        props.data.recordingState?.type === 'Recording' ||
        props.data.recordingState?.type === 'Starting' ||
        isStopping;

    const startedAtMs =
        props.data.recordingState?.type === 'Recording'
            ? props.data.recordingState.started_at_ms
            : null;
    const timer = useRecordingTimer(startedAtMs);

    const startDisabled = isStartDisabled({
        isWindows: props.settings.isWindows,
        captureMode: props.settings.captureMode,
        recordingState: props.data.recordingState,
    });

    return {
        isRecording,
        isStopping,
        isBusy,
        timerLabel: isRecording ? timer.label : '00:00:00',
        startDisabled: isStopping ? true : isBusy ? false : startDisabled,
        onPrimaryClick: isBusy ? props.actions.onStop : props.actions.onStart,
        onForceStop: props.actions.onForceStop,
        primaryLabel: isStopping ? 'Stopping...' : isBusy ? 'Stop' : 'Start',
        primaryVariant: isBusy ? ('danger' as const) : ('primary' as const),
        outputDirRowProps: {
            outputDir: props.settings.outputDir,
            effectiveOutputDir: props.settings.effectiveOutputDir,
            outputDirResolveError: props.settings.outputDirResolveError,
            onChooseOutputDir: props.actions.onChooseOutputDir,
            onOpenOutputDir: props.actions.onOpenOutputDir,
        },
    };
}
