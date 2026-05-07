import { useCallback, useEffect, useState } from 'react';

import { transcriptionListSupportedModels } from '@/shared/api';
import { mapSupportedModel } from './transcriptionMapping';
import type { SupportedTranscriptionModel } from './transcriptionTypes';

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

export function useTranscriptionLifecycle(props: {
    safeInvoke: SafeInvoke;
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
        refreshSupportedModels,
    };
}
