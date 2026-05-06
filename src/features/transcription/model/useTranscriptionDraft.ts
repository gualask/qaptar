import { useCallback, useEffect, useRef, useState } from 'react';

import {
    DEFAULT_MODEL_REPO_ID,
    type TranscriptionConfigDraft,
    type TranscriptionDefaults,
} from './transcriptionTypes';

type Options = {
    defaults: TranscriptionDefaults;
    persistDefaults: (next: TranscriptionDefaults) => Promise<void>;
    persistEnabled: boolean;
};

export function useTranscriptionDraft(opts: Options) {
    const [draft, setDraft] = useState<TranscriptionConfigDraft>({
        wavPath: null,
        modelRepoId: opts.defaults.modelRepoId || DEFAULT_MODEL_REPO_ID,
        modelRevision: opts.defaults.modelRevision,
        language: opts.defaults.language,
        returnTimestamps: opts.defaults.returnTimestamps,
        cpuThreads: opts.defaults.cpuThreads,
        chunkLenS: opts.defaults.chunkLenS,
        overlapS: opts.defaults.overlapS,
        parakeetTdt: opts.defaults.parakeetTdt,
    });

    const userTouchedDefaultsRef = useRef(false);
    const lastAppliedDefaultsRef = useRef(opts.defaults);

    useEffect(() => {
        const prev = lastAppliedDefaultsRef.current;
        const next = opts.defaults;
        lastAppliedDefaultsRef.current = next;

        if (userTouchedDefaultsRef.current) return;
        if (
            prev.modelRepoId !== next.modelRepoId ||
            prev.modelRevision !== next.modelRevision ||
            prev.language !== next.language ||
            prev.returnTimestamps !== next.returnTimestamps ||
            prev.cpuThreads !== next.cpuThreads ||
            prev.chunkLenS !== next.chunkLenS ||
            prev.overlapS !== next.overlapS ||
            prev.parakeetTdt.skipLowLevelEnabled !== next.parakeetTdt.skipLowLevelEnabled ||
            prev.parakeetTdt.skipLowLevelRmsThreshold !==
                next.parakeetTdt.skipLowLevelRmsThreshold ||
            prev.parakeetTdt.skipLowLevelPeakAbsThreshold !==
                next.parakeetTdt.skipLowLevelPeakAbsThreshold ||
            prev.parakeetTdt.dropPunctOnly !== next.parakeetTdt.dropPunctOnly ||
            prev.parakeetTdt.encoderBackend !== next.parakeetTdt.encoderBackend ||
            prev.parakeetTdt.precisionOverride !== next.parakeetTdt.precisionOverride
        ) {
            setDraft((current) => ({
                ...current,
                modelRepoId: next.modelRepoId || DEFAULT_MODEL_REPO_ID,
                modelRevision: next.modelRevision,
                language: next.language,
                returnTimestamps: next.returnTimestamps,
                cpuThreads: next.cpuThreads,
                chunkLenS: next.chunkLenS,
                overlapS: next.overlapS,
                parakeetTdt: next.parakeetTdt,
            }));
        }
    }, [opts.defaults]);

    useEffect(() => {
        if (!userTouchedDefaultsRef.current) return;
        if (!opts.persistEnabled) return;

        const timeout = setTimeout(() => {
            void opts.persistDefaults({
                modelRepoId: draft.modelRepoId,
                modelRevision: draft.modelRevision,
                language: draft.language,
                returnTimestamps: draft.returnTimestamps,
                cpuThreads: draft.cpuThreads,
                chunkLenS: draft.chunkLenS,
                overlapS: draft.overlapS,
                parakeetTdt: draft.parakeetTdt,
            });
        }, 400);

        return () => clearTimeout(timeout);
    }, [
        draft.language,
        draft.modelRepoId,
        draft.modelRevision,
        draft.returnTimestamps,
        draft.cpuThreads,
        draft.chunkLenS,
        draft.overlapS,
        draft.parakeetTdt.skipLowLevelEnabled,
        draft.parakeetTdt.skipLowLevelRmsThreshold,
        draft.parakeetTdt.skipLowLevelPeakAbsThreshold,
        draft.parakeetTdt.dropPunctOnly,
        draft.parakeetTdt.encoderBackend,
        draft.parakeetTdt.precisionOverride,
        opts.persistDefaults,
        opts.persistEnabled,
        draft.parakeetTdt,
    ]);

    const setWavPath = useCallback((wavPath: string | null) => {
        setDraft((current) => ({ ...current, wavPath }));
    }, []);

    const setModelRepoId = useCallback((modelRepoId: string) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, modelRepoId }));
    }, []);

    const setModelRevision = useCallback((modelRevision: string) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, modelRevision }));
    }, []);

    const setLanguage = useCallback((language: string) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, language }));
    }, []);

    const setReturnTimestamps = useCallback((returnTimestamps: boolean) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, returnTimestamps }));
    }, []);

    const setCpuThreads = useCallback((cpuThreads: number) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, cpuThreads }));
    }, []);

    const setChunkLenS = useCallback((chunkLenS: number) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, chunkLenS }));
    }, []);

    const setOverlapS = useCallback((overlapS: number) => {
        userTouchedDefaultsRef.current = true;
        setDraft((current) => ({ ...current, overlapS }));
    }, []);

    const setParakeetTdt = useCallback(
        (patch: Partial<TranscriptionConfigDraft['parakeetTdt']>) => {
            userTouchedDefaultsRef.current = true;
            setDraft((current) => ({
                ...current,
                parakeetTdt: { ...current.parakeetTdt, ...patch },
            }));
        },
        [],
    );

    return {
        draft,
        setWavPath,
        setModelRepoId,
        setModelRevision,
        setLanguage,
        setReturnTimestamps,
        setCpuThreads,
        setChunkLenS,
        setOverlapS,
        setParakeetTdt,
    };
}
