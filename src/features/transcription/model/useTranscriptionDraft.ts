import { useCallback, useEffect, useReducer, useRef } from 'react';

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

type Action =
    | { type: 'patch'; payload: Partial<TranscriptionConfigDraft> }
    | { type: 'patchParakeet'; payload: Partial<TranscriptionConfigDraft['parakeetTdt']> }
    | { type: 'applyDefaults'; payload: TranscriptionDefaults };

function buildInitial(defaults: TranscriptionDefaults): TranscriptionConfigDraft {
    return {
        wavPath: null,
        modelRepoId: defaults.modelRepoId || DEFAULT_MODEL_REPO_ID,
        modelRevision: defaults.modelRevision,
        language: defaults.language,
        returnTimestamps: defaults.returnTimestamps,
        cpuThreads: defaults.cpuThreads,
        chunkLenS: defaults.chunkLenS,
        overlapS: defaults.overlapS,
        parakeetTdt: defaults.parakeetTdt,
    };
}

function reducer(state: TranscriptionConfigDraft, action: Action): TranscriptionConfigDraft {
    switch (action.type) {
        case 'patch':
            return { ...state, ...action.payload };
        case 'patchParakeet':
            return { ...state, parakeetTdt: { ...state.parakeetTdt, ...action.payload } };
        case 'applyDefaults': {
            const next = action.payload;
            return {
                ...state,
                modelRepoId: next.modelRepoId || DEFAULT_MODEL_REPO_ID,
                modelRevision: next.modelRevision,
                language: next.language,
                returnTimestamps: next.returnTimestamps,
                cpuThreads: next.cpuThreads,
                chunkLenS: next.chunkLenS,
                overlapS: next.overlapS,
                parakeetTdt: next.parakeetTdt,
            };
        }
    }
}

function defaultsChanged(prev: TranscriptionDefaults, next: TranscriptionDefaults): boolean {
    return (
        prev.modelRepoId !== next.modelRepoId ||
        prev.modelRevision !== next.modelRevision ||
        prev.language !== next.language ||
        prev.returnTimestamps !== next.returnTimestamps ||
        prev.cpuThreads !== next.cpuThreads ||
        prev.chunkLenS !== next.chunkLenS ||
        prev.overlapS !== next.overlapS ||
        prev.parakeetTdt.skipLowLevelEnabled !== next.parakeetTdt.skipLowLevelEnabled ||
        prev.parakeetTdt.skipLowLevelRmsThreshold !== next.parakeetTdt.skipLowLevelRmsThreshold ||
        prev.parakeetTdt.skipLowLevelPeakAbsThreshold !==
            next.parakeetTdt.skipLowLevelPeakAbsThreshold ||
        prev.parakeetTdt.dropPunctOnly !== next.parakeetTdt.dropPunctOnly ||
        prev.parakeetTdt.encoderBackend !== next.parakeetTdt.encoderBackend ||
        prev.parakeetTdt.precisionOverride !== next.parakeetTdt.precisionOverride
    );
}

export function useTranscriptionDraft(opts: Options) {
    const [draft, dispatch] = useReducer(reducer, opts.defaults, buildInitial);

    const userTouchedDefaultsRef = useRef(false);
    const lastAppliedDefaultsRef = useRef(opts.defaults);

    useEffect(() => {
        const prev = lastAppliedDefaultsRef.current;
        const next = opts.defaults;
        lastAppliedDefaultsRef.current = next;

        if (userTouchedDefaultsRef.current) return;
        if (defaultsChanged(prev, next)) {
            dispatch({ type: 'applyDefaults', payload: next });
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
        draft.parakeetTdt,
        opts.persistDefaults,
        opts.persistEnabled,
    ]);

    const setWavPath = useCallback((wavPath: string | null) => {
        dispatch({ type: 'patch', payload: { wavPath } });
    }, []);

    const patchTouched = useCallback((payload: Partial<TranscriptionConfigDraft>) => {
        userTouchedDefaultsRef.current = true;
        dispatch({ type: 'patch', payload });
    }, []);

    const setModelRepoId = useCallback(
        (modelRepoId: string) => patchTouched({ modelRepoId }),
        [patchTouched],
    );
    const setModelRevision = useCallback(
        (modelRevision: string) => patchTouched({ modelRevision }),
        [patchTouched],
    );
    const setLanguage = useCallback(
        (language: string) => patchTouched({ language }),
        [patchTouched],
    );
    const setReturnTimestamps = useCallback(
        (returnTimestamps: boolean) => patchTouched({ returnTimestamps }),
        [patchTouched],
    );
    const setCpuThreads = useCallback(
        (cpuThreads: number) => patchTouched({ cpuThreads }),
        [patchTouched],
    );
    const setChunkLenS = useCallback(
        (chunkLenS: number) => patchTouched({ chunkLenS }),
        [patchTouched],
    );
    const setOverlapS = useCallback(
        (overlapS: number) => patchTouched({ overlapS }),
        [patchTouched],
    );

    const setParakeetTdt = useCallback(
        (patch: Partial<TranscriptionConfigDraft['parakeetTdt']>) => {
            userTouchedDefaultsRef.current = true;
            dispatch({ type: 'patchParakeet', payload: patch });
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
