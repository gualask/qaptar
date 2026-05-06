import { useCallback, useState } from 'react';
import { windowsListActiveAudioSessionPids, windowsListProcesses } from '@/shared/api';
import type { ProcessInfo } from '@/types';

export function useAppCandidates() {
    const [processes, setProcesses] = useState<ProcessInfo[]>([]);
    const [activeAudioPids, setActiveAudioPids] = useState<number[]>([]);

    const refreshProcesses = useCallback(async () => {
        setProcesses(await windowsListProcesses());
    }, []);

    const refreshActiveAudioPids = useCallback(async () => {
        setActiveAudioPids(await windowsListActiveAudioSessionPids());
    }, []);

    return {
        processes,
        activeAudioPids,
        refreshProcesses,
        refreshActiveAudioPids,
    };
}
