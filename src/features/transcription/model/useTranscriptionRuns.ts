import { useCallback, useRef, useState } from 'react';

import {
    transcriptionCleanOldRuns,
    transcriptionDeleteRun,
    transcriptionGetRunChunks,
    transcriptionListRuns,
} from '@/shared/api';

import { mapRunChunksResponse, mapRunListItem } from './transcriptionMapping';
import { RUNS_LIMIT, type RunListItem, type RunStateSummary } from './transcriptionTypes';

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type Options = {
    safeInvoke: SafeInvoke;
    appendUiError: (message: string) => void;
};

export function useTranscriptionRuns(opts: Options) {
    const safeInvoke = opts.safeInvoke;
    const appendUiError = opts.appendUiError;

    const [runStatePath, setRunStatePath] = useState<string | null>(null);
    const [runSummary, setRunSummary] = useState<RunStateSummary | null>(null);
    const [runs, setRuns] = useState<RunListItem[]>([]);

    const lastSkippedCorruptedRunsRef = useRef<number>(0);

    const syncRunStatePath = useCallback((path: string | null) => {
        setRunStatePath(path);
        if (!path) {
            setRunSummary(null);
        }
    }, []);

    const refreshRunSummary = useCallback(async (path: string | null) => {
        const trimmedPath = (path ?? '').trim();
        if (!trimmedPath) {
            setRunSummary(null);
            return;
        }
        try {
            const summary = await transcriptionGetRunChunks(trimmedPath);
            setRunSummary(mapRunChunksResponse(summary));
        } catch {
            setRunSummary(null);
        }
    }, []);

    const refreshRuns = useCallback(async () => {
        const response = await safeInvoke('transcription_list_runs', () =>
            transcriptionListRuns({
                limit: RUNS_LIMIT,
            }),
        );

        if (!response) return;

        if (
            response.skipped_corrupted > 0 &&
            response.skipped_corrupted !== lastSkippedCorruptedRunsRef.current
        ) {
            appendUiError(
                `Skipped ${response.skipped_corrupted} corrupted transcription run` +
                    `${response.skipped_corrupted === 1 ? '' : 's'} in runs directory.`,
            );
        }
        lastSkippedCorruptedRunsRef.current = response.skipped_corrupted;

        setRuns(response.items.map(mapRunListItem));
    }, [appendUiError, safeInvoke]);

    const selectRun = useCallback(
        async (path: string) => {
            const trimmedPath = path.trim();
            if (!trimmedPath) {
                syncRunStatePath(null);
                setRunSummary(null);
                return;
            }
            setRunStatePath(trimmedPath);
            await refreshRunSummary(trimmedPath);
        },
        [refreshRunSummary, syncRunStatePath],
    );

    const deleteRun = useCallback(
        async (path: string) => {
            await safeInvoke('transcription_delete_run', () => transcriptionDeleteRun(path));
            if (runStatePath?.trim() === path.trim()) {
                syncRunStatePath(null);
                setRunSummary(null);
            }
            await refreshRuns();
        },
        [refreshRuns, runStatePath, safeInvoke, syncRunStatePath],
    );

    const cleanOldRuns = useCallback(async () => {
        await safeInvoke('transcription_clean_old_runs', () =>
            transcriptionCleanOldRuns(RUNS_LIMIT),
        );
        await refreshRuns();
    }, [refreshRuns, safeInvoke]);

    return {
        runStatePath,
        runSummary,
        runs,
        setRunSummary,
        syncRunStatePath,
        refreshRunSummary,
        refreshRuns,
        selectRun,
        deleteRun,
        cleanOldRuns,
    };
}
