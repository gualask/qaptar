import { useCallback } from 'react';

import {
    transcriptionCancel,
    transcriptionRedoChunk,
    transcriptionResume,
    transcriptionStart,
} from '@/shared/api';

import { startArgsFromDraft, type TranscriptionConfigDraft } from './transcriptionTypes';

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type Options = {
    safeInvoke: SafeInvoke;
    draft: TranscriptionConfigDraft;
    runStatePath: string | null;
    clearLiveChunks: () => void;
    syncRunStatePath: (path: string | null) => void;
    refreshRunSummary: (path: string | null) => Promise<void>;
    refreshRuns: () => Promise<void>;
};

export function useTranscriptionRunActions(opts: Options) {
    const {
        safeInvoke,
        draft,
        runStatePath,
        clearLiveChunks,
        syncRunStatePath,
        refreshRunSummary,
        refreshRuns,
    } = opts;

    const refreshAfterRunMutation = useCallback(
        async (runPath: string) => {
            await refreshRunSummary(runPath);
            await refreshRuns();
        },
        [refreshRunSummary, refreshRuns],
    );

    const getSelectedRunPath = useCallback(() => {
        return (runStatePath ?? '').trim();
    }, [runStatePath]);

    const buildRunMutationInput = useCallback(() => {
        clearLiveChunks();
        const selectedRunPath = getSelectedRunPath();
        if (!selectedRunPath) return null;
        return { runPath: selectedRunPath };
    }, [clearLiveChunks, getSelectedRunPath]);

    const start = useCallback(async () => {
        clearLiveChunks();
        const args = startArgsFromDraft(draft);
        if (!args) return;

        const runPath = await safeInvoke('transcription_start', () => transcriptionStart(args));
        if (!runPath) return;

        syncRunStatePath(runPath);
        await refreshRunSummary(runPath);
        await refreshRuns();
    }, [clearLiveChunks, draft, refreshRunSummary, refreshRuns, safeInvoke, syncRunStatePath]);

    const cancel = useCallback(async () => {
        await safeInvoke('transcription_cancel', transcriptionCancel);
    }, [safeInvoke]);

    const resume = useCallback(async (): Promise<'ok' | 'failed' | 'noop'> => {
        const prepared = buildRunMutationInput();
        if (!prepared) return 'noop';

        const result = await safeInvoke('transcription_resume', () =>
            transcriptionResume({
                run_state_path: prepared.runPath,
                // TODO: reintroduce overrides with redesigned UX.
                overrides: {},
                start_from_chunk: null,
            }),
        );

        await refreshAfterRunMutation(prepared.runPath);
        return result === null ? 'failed' : 'ok';
    }, [buildRunMutationInput, refreshAfterRunMutation, safeInvoke]);

    const redoChunkAt = useCallback(
        async (chunkIndex: number) => {
            if (!Number.isFinite(chunkIndex) || chunkIndex < 0) return;
            const prepared = buildRunMutationInput();
            if (!prepared) return;

            await safeInvoke('transcription_redo_chunk', () =>
                transcriptionRedoChunk({
                    run_state_path: prepared.runPath,
                    chunk_index: Math.trunc(chunkIndex),
                    // TODO: reintroduce overrides with redesigned UX.
                    overrides: {},
                }),
            );

            await refreshAfterRunMutation(prepared.runPath);
        },
        [buildRunMutationInput, refreshAfterRunMutation, safeInvoke],
    );

    return {
        start,
        cancel,
        resume,
        redoChunkAt,
    };
}
