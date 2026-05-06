import { useCallback } from 'react';

import type { RunListItem, RunStateSummary } from './transcriptionTypes';

export function useTranscriptionRunSelection(props: {
    runs: RunListItem[];
    setWavPath: (nextWavPath: string | null) => void;
    selectRun: (path: string) => Promise<void>;
    syncRunStatePath: (path: string | null) => void;
    setRunSummary: (next: RunStateSummary | null) => void;
    clearLiveChunks: () => void;
}) {
    const { runs, setWavPath, selectRun, syncRunStatePath, setRunSummary, clearLiveChunks } = props;

    const clearRunSelection = useCallback(() => {
        syncRunStatePath(null);
        setRunSummary(null);
        clearLiveChunks();
    }, [clearLiveChunks, setRunSummary, syncRunStatePath]);

    const setWavPathAndClearRunSelection = useCallback(
        (nextWavPath: string | null) => {
            setWavPath(nextWavPath);
            clearRunSelection();
        },
        [clearRunSelection, setWavPath],
    );

    const selectRunAndSyncWav = useCallback(
        async (path: string) => {
            const trimmedPath = path.trim();
            if (!trimmedPath) {
                clearRunSelection();
                return;
            }
            clearLiveChunks();
            const selectedRun = runs.find((run) => run.runStatePath === trimmedPath);
            if (selectedRun?.wavPath) {
                setWavPath(selectedRun.wavPath);
            }
            await selectRun(trimmedPath);
        },
        [clearLiveChunks, clearRunSelection, runs, selectRun, setWavPath],
    );

    const setRunStatePathAndSync = useCallback(
        (nextPath: string | null) => {
            if (!(nextPath ?? '').trim()) {
                clearRunSelection();
                return;
            }
            clearLiveChunks();
            syncRunStatePath(nextPath);
        },
        [clearLiveChunks, clearRunSelection, syncRunStatePath],
    );

    return {
        setWavPathAndClearRunSelection,
        selectRunAndSyncWav,
        setRunStatePathAndSync,
    };
}
