import { useCallback, useMemo, useState } from 'react';
import {
    TRANSCRIPTION_EVENTS,
    transcriptionClearLogs,
    transcriptionGetLogs,
    transcriptionReleaseResources,
} from '@/shared/api';
import { useBackendLogs } from '@/shared/hooks/useBackendLogs';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { canStartTranscription } from './transcriptionLogic';
import type { TranscriptionDefaults } from './transcriptionTypes';
import { useTranscriptionDraft } from './useTranscriptionDraft';
import { useTranscriptionEvents } from './useTranscriptionEvents';
import { useTranscriptionFileActions } from './useTranscriptionFileActions';
import { useTranscriptionLifecycle } from './useTranscriptionLifecycle';
import { useTranscriptionRunActions } from './useTranscriptionRunActions';
import { useTranscriptionRunSelection } from './useTranscriptionRunSelection';
import { useTranscriptionRuns } from './useTranscriptionRuns';

export type {
    ChunkUiStatus,
    RunListItem,
    RunStateSummary,
    TranscriptionConfigDraft,
} from './transcriptionTypes';

export function useTranscription(
    appendUiError: (message: string) => void,
    opts: {
        defaults: TranscriptionDefaults;
        persistDefaults: (next: TranscriptionDefaults) => Promise<void>;
    },
) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const [persistAsDefaults, setPersistAsDefaults] = useState<boolean>(true);
    const logs = useBackendLogs(appendUiError, {
        eventName: TRANSCRIPTION_EVENTS.log,
        getLogs: transcriptionGetLogs,
        clearLogs: transcriptionClearLogs,
    });
    const { state, progress, modelDownload, liveChunks, setState, clearLiveChunks } =
        useTranscriptionEvents();

    const {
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
    } = useTranscriptionDraft({ ...opts, persistEnabled: persistAsDefaults });

    const {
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
    } = useTranscriptionRuns({ safeInvoke, appendUiError });

    const { setWavPathAndClearRunSelection, selectRunAndSyncWav, setRunStatePathAndSync } =
        useTranscriptionRunSelection({
            runs,
            setWavPath,
            selectRun,
            syncRunStatePath,
            setRunSummary,
            clearLiveChunks,
        });

    const runSummaryWavPath = runSummary?.wavPath ?? null;
    const { supportedModels, refreshState, refreshSupportedModels } = useTranscriptionLifecycle({
        safeInvoke,
        setState,
        refreshRuns,
        runStatePath,
        runSummaryWavPath,
        setWavPath,
        draftModelRepoId: draft.modelRepoId,
        draftModelRevision: draft.modelRevision,
        setModelRepoId,
        setModelRevision,
    });

    const isRunning = state?.type === 'Running';
    const selectedRunWavPath = useMemo(
        () => runs.find((run) => run.runStatePath === runStatePath)?.wavPath ?? null,
        [runStatePath, runs],
    );
    const outputWavPath = runSummary?.wavPath ?? selectedRunWavPath ?? draft.wavPath ?? null;
    const hasSupportedSelectedModel = supportedModels.some(
        (model) =>
            model.repoId === draft.modelRepoId.trim() &&
            model.revision === draft.modelRevision.trim(),
    );
    const canStart = canStartTranscription(isRunning, draft) && hasSupportedSelectedModel;

    const { start, cancel, resume, redoChunkAt } = useTranscriptionRunActions({
        safeInvoke,
        draft,
        runStatePath,
        clearLiveChunks,
        syncRunStatePath,
        refreshRunSummary,
        refreshRuns,
    });

    const { chooseWav, chooseRunState, openOutputDir, openRunTranscript } =
        useTranscriptionFileActions({
            safeInvoke,
            outputWavPath,
            runStatePath,
            setWavPath: setWavPathAndClearRunSelection,
            onSelectRunPath: selectRunAndSyncWav,
        });

    const releaseResources = useCallback(async () => {
        await safeInvoke('transcription_release_resources', transcriptionReleaseResources);
    }, [safeInvoke]);

    const lifecycleActions = useMemo(
        () => ({
            refreshState,
            refreshRuns,
            refreshSupportedModels,
            refreshLogs: logs.loadLogs,
            clearLogs: logs.clearLogs,
            releaseResources,
        }),
        [
            logs.clearLogs,
            logs.loadLogs,
            refreshRuns,
            refreshState,
            refreshSupportedModels,
            releaseResources,
        ],
    );

    const settingsActions = useMemo(
        () => ({
            chooseWav,
            setWavPath: setWavPathAndClearRunSelection,
            setModelRepoId,
            setModelRevision,
            setLanguage,
            setReturnTimestamps,
            setCpuThreads,
            setChunkLenS,
            setOverlapS,
            setParakeetTdt,
            setPersistAsDefaults,
        }),
        [
            chooseWav,
            setLanguage,
            setModelRepoId,
            setModelRevision,
            setReturnTimestamps,
            setCpuThreads,
            setWavPathAndClearRunSelection,
            setChunkLenS,
            setOverlapS,
            setParakeetTdt,
        ],
    );

    const runManagementActions = useMemo(
        () => ({
            selectRun: selectRunAndSyncWav,
            deleteRun,
            cleanOldRuns,
            chooseRunState,
            setRunStatePath: setRunStatePathAndSync,
            openOutputDir,
            openRunTranscript,
        }),
        [
            cleanOldRuns,
            chooseRunState,
            deleteRun,
            openOutputDir,
            openRunTranscript,
            setRunStatePathAndSync,
            selectRunAndSyncWav,
        ],
    );

    const runOperationActions = useMemo(
        () => ({
            start,
            cancel,
            resume,
            redoChunkAt,
        }),
        [cancel, redoChunkAt, resume, start],
    );

    const actions = useMemo(
        () => ({
            ...lifecycleActions,
            ...settingsActions,
            ...runManagementActions,
            ...runOperationActions,
        }),
        [lifecycleActions, settingsActions, runManagementActions, runOperationActions],
    );

    return {
        state,
        progress,
        modelDownload,
        logs: logs.backendLogs,
        runStatePath,
        runSummary,
        liveChunks,
        runs,
        supportedModels,
        draft,
        persistAsDefaults,
        isRunning,
        canStart,
        actions,
    };
}
