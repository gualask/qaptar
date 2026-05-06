import { useEffect, useMemo, useRef, useState } from 'react';
import { recordingSetMeterEnabled } from '@/shared/api';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';
import type { LevelMeterSample, LevelMeterSource, RecordingState } from '@/types';
import { useMeterHistory } from './useMeterHistory';
import { useUiActive } from './useUiActive';

export function useLevelMeters(
    appendUiError: (message: string) => void,
    params: {
        recordingState: RecordingState | null;
    },
) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const uiActive = useUiActive({
        pollWhileRecording: params.recordingState?.type === 'Recording',
    });
    const [outputSample, setOutputSample] = useState<LevelMeterSample | null>(null);
    const [micSample, setMicSample] = useState<LevelMeterSample | null>(null);
    const [historyVersion, setHistoryVersion] = useState(0);
    const { historyRef, push: pushHistory, reset: resetHistory } = useMeterHistory();
    const shouldEnableRef = useRef(false);

    const shouldEnable = useMemo(() => {
        return uiActive && params.recordingState?.type === 'Recording';
    }, [params.recordingState?.type, uiActive]);

    shouldEnableRef.current = shouldEnable;

    useTauriEvent<LevelMeterSample>(
        'qaptar://level-meter',
        (sample) => {
            if (!shouldEnableRef.current) return;

            if (sample.source === 'mic') {
                setMicSample(sample);
            } else {
                setOutputSample(sample);
            }
            pushHistory(sample.source as LevelMeterSource, sample.rms_dbfs);
            setHistoryVersion((v) => (v + 1) % 1_000_000);
        },
        true,
    );

    useEffect(() => {
        void safeInvoke('recording_set_meter_enabled', () =>
            recordingSetMeterEnabled(shouldEnable),
        );
        if (!shouldEnable) {
            setOutputSample(null);
            setMicSample(null);
            resetHistory();
            setHistoryVersion((v) => (v + 1) % 1_000_000);
        }
    }, [resetHistory, safeInvoke, shouldEnable]);

    useEffect(() => {
        return () => {
            void safeInvoke('recording_set_meter_enabled', () => recordingSetMeterEnabled(false));
        };
    }, [safeInvoke]);

    return {
        uiActive,
        shouldEnable,
        outputSample,
        micSample,
        historyRef,
        historyVersion,
    };
}
