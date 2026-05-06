import { useCallback, useEffect, useState } from 'react';

import { transcriptionGetState, transcriptionListSupportedModels } from '@/shared/api';
import type { TranscriptionState } from '@/types';
import { mapSupportedModel } from './transcriptionMapping';
import type { SupportedTranscriptionModel } from './transcriptionTypes';

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

export function useTranscriptionLifecycle(props: {
    safeInvoke: SafeInvoke;
    setState: (nextState: TranscriptionState) => void;
    refreshRuns: () => Promise<void>;
    runStatePath: string | null;
    runSummaryWavPath: string | null;
    setWavPath: (nextWavPath: string | null) => void;
    draftModelRepoId: string;
    draftModelRevision: string;
    setModelRepoId: (next: string) => void;
    setModelRevision: (next: string) => void;
}) {
    const {
        safeInvoke,
        setState,
        refreshRuns,
        runStatePath,
        runSummaryWavPath,
        setWavPath,
        draftModelRepoId,
        draftModelRevision,
        setModelRepoId,
        setModelRevision,
    } = props;

    const [supportedModels, setSupportedModels] = useState<SupportedTranscriptionModel[]>([]);

    const refreshState = useCallback(async () => {
        const nextState = await safeInvoke('transcription_get_state', transcriptionGetState);
        if (nextState) setState(nextState);
    }, [safeInvoke, setState]);

    const refreshSupportedModels = useCallback(async () => {
        const models = await safeInvoke(
            'transcription_list_supported_models',
            transcriptionListSupportedModels,
        );
        if (!models) return;
        setSupportedModels(models.map(mapSupportedModel));
    }, [safeInvoke]);

    useEffect(() => {
        if (!runStatePath) return;
        if (!runSummaryWavPath) return;
        setWavPath(runSummaryWavPath);
    }, [runStatePath, runSummaryWavPath, setWavPath]);

    useEffect(() => {
        void refreshState();
    }, [refreshState]);

    useEffect(() => {
        const timeout = setTimeout(() => {
            void refreshRuns();
        }, 250);
        return () => clearTimeout(timeout);
    }, [refreshRuns]);

    useEffect(() => {
        void refreshSupportedModels();
    }, [refreshSupportedModels]);

    useEffect(() => {
        if (supportedModels.length === 0) return;

        const normalizedRepoId = draftModelRepoId.trim();
        const normalizedRevision = draftModelRevision.trim();
        const isSupportedSelection = supportedModels.some(
            (model) => model.repoId === normalizedRepoId && model.revision === normalizedRevision,
        );
        if (isSupportedSelection) return;

        const fallback = supportedModels[0];
        setModelRepoId(fallback.repoId);
        setModelRevision(fallback.revision);
    }, [draftModelRepoId, draftModelRevision, setModelRepoId, setModelRevision, supportedModels]);

    return {
        supportedModels,
        refreshState,
        refreshSupportedModels,
    };
}
