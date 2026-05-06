import { useMemo, useState } from 'react';
import type { ChunkUiStatus, RunListItem } from '@/features/transcription/model/transcriptionTypes';
import { ConfirmDialog } from '@/shared/ui/ConfirmDialog';
import { LogsPanel } from '@/shared/ui/LogsPanel';
import { Panel } from '@/shared/ui/Panel';
import type {
    LogEntry,
    TranscriptionChunkEvent,
    TranscriptionProgress,
    TranscriptionState,
} from '@/types';
import { TranscriptionChunkList } from './TranscriptionChunkList';
import { TranscriptionHeader } from './TranscriptionHeader';
import { TranscriptionRunBar, type TranscriptionRunOption } from './TranscriptionRunBar';
import {
    buildRunOptions,
    deriveRunStatus,
    effectiveProgress,
    mergeChunks,
    summarizeChunks,
} from './transcriptionMainViewModel';
import { useTranscriptionRunConfirmDialog } from './useTranscriptionRunConfirmDialog';

export type TranscriptionChunkSummary = {
    index: number;
    status: ChunkUiStatus;
    text: string;
    error: string | null;
};

export type TranscriptionRunSummary = {
    totalChunks: number;
    doneChunks: number;
    errorChunks: number;
    pendingChunks: number;
    chunks: TranscriptionChunkSummary[];
    wavPath: string;
};

export type TranscriptionMainData = {
    state: TranscriptionState | null;
    progress: TranscriptionProgress | null;
    runStatePath: string | null;
    logs: LogEntry[];
    canStart: boolean;
    selectedWavPath: string | null;
    liveChunks: TranscriptionChunkEvent[];
    runSummary: TranscriptionRunSummary | null;
    runs: RunListItem[];
};

export type TranscriptionMainActions = {
    onStart: () => Promise<void> | void;
    onResume: () => Promise<'ok' | 'failed' | 'noop'>;
    onCancel: () => Promise<void> | void;
    onChooseInputWav: () => Promise<void> | void;
    onClearSelectedRun: () => Promise<void> | void;
    onOpenOutputDir: () => Promise<void> | void;
    onOpenRunTranscript: () => Promise<void> | void;
    onChooseRunState: () => Promise<void> | void;
    onClearLogs: () => Promise<void> | void;
    onRedoChunkAt: (chunkIndex: number) => Promise<void> | void;
    onRefreshRuns: () => Promise<void> | void;
    onSelectRun: (runStatePath: string) => Promise<void> | void;
    onDeleteRun: (runStatePath: string) => Promise<void> | void;
};

function currentRunInputPath(state: TranscriptionState | null): string | null {
    if (!state || state.type === 'Idle') return null;
    return state.wav_path;
}

export function TranscriptionMain(props: {
    data: TranscriptionMainData;
    actions: TranscriptionMainActions;
}) {
    const progress = useMemo(
        () => effectiveProgress(props.data.state, props.data.progress),
        [props.data.progress, props.data.state],
    );
    const isRunning = props.data.state?.type === 'Running';
    const cancelRequested =
        props.data.state?.type === 'Running' && props.data.state.cancel_requested;
    const selectedRunPath = (props.data.runStatePath ?? '').trim();
    const hasSelectedRun = selectedRunPath.length > 0;

    const selectedInputPath = props.data.selectedWavPath?.trim() ?? '';
    const runInputPath = useMemo(() => currentRunInputPath(props.data.state), [props.data.state]);

    const runOptions = useMemo<TranscriptionRunOption[]>(
        () => buildRunOptions(props.data.runs),
        [props.data.runs],
    );

    const mergedChunks = useMemo(
        () => mergeChunks(props.data.runSummary?.chunks ?? [], props.data.liveChunks),
        [props.data.liveChunks, props.data.runSummary?.chunks],
    );
    const derivedChunkStats = useMemo(() => summarizeChunks(mergedChunks), [mergedChunks]);

    const totalChunks =
        progress?.total_chunks ?? props.data.runSummary?.totalChunks ?? derivedChunkStats.total;
    const doneChunks =
        progress?.done_chunks ?? props.data.runSummary?.doneChunks ?? derivedChunkStats.done;
    const pendingChunks =
        progress != null
            ? Math.max(progress.total_chunks - progress.done_chunks, 0)
            : (props.data.runSummary?.pendingChunks ?? derivedChunkStats.pending);
    const errorChunks =
        progress != null
            ? derivedChunkStats.error
            : (props.data.runSummary?.errorChunks ?? derivedChunkStats.error);
    const progressPercent =
        progress?.percent ??
        (totalChunks > 0
            ? Math.round((doneChunks / totalChunks) * 100)
            : derivedChunkStats.percent);
    const canOpenRunTranscript =
        hasSelectedRun &&
        !isRunning &&
        totalChunks > 0 &&
        doneChunks >= totalChunks &&
        pendingChunks === 0 &&
        errorChunks === 0;
    const stateStatus = deriveRunStatus({
        isRunning,
        hasSelectedRun,
        totalChunks,
        doneChunks,
        pendingChunks,
        errorChunks,
    });

    const hasPendingSelectedRun = hasSelectedRun && pendingChunks > 0;
    const primaryActionLabel: 'Start' | 'Resume' = hasPendingSelectedRun ? 'Resume' : 'Start';
    const canPrimaryAction = hasPendingSelectedRun ? true : props.data.canStart;

    const confirmDialog = useTranscriptionRunConfirmDialog({
        onDeleteRun: props.actions.onDeleteRun,
        onStart: props.actions.onStart,
    });

    const [resumeFailedPath, setResumeFailedPath] = useState<string | null>(null);

    const handleStartOrResume = () => {
        if (isRunning) {
            void props.actions.onCancel();
            return;
        }
        if (hasPendingSelectedRun) {
            void (async () => {
                const result = await props.actions.onResume();
                if (result === 'failed') setResumeFailedPath(selectedRunPath);
            })();
            return;
        }
        if (hasSelectedRun) {
            confirmDialog.requestOverwriteRun(selectedRunPath);
            return;
        }
        void props.actions.onStart();
    };

    const handleConfirmForceRestart = () => {
        setResumeFailedPath(null);
        void (async () => {
            await props.actions.onClearSelectedRun();
            await props.actions.onStart();
        })();
    };

    return (
        <div className="flex-1 min-h-0 overflow-hidden flex flex-col">
            <TranscriptionHeader
                isRunning={isRunning}
                cancelRequested={cancelRequested}
                canStart={canPrimaryAction}
                primaryActionLabel={primaryActionLabel}
                selectedInputPath={selectedInputPath}
                runInputPath={runInputPath}
                hasSelectedRun={hasSelectedRun}
                onChooseInputWav={() => void props.actions.onChooseInputWav()}
                onOpenOutputDir={() => void props.actions.onOpenOutputDir()}
                onStart={handleStartOrResume}
                onCancel={() => void props.actions.onCancel()}
            />

            <div className="px-5 pb-5 flex-1 min-h-0 flex flex-col gap-3 overflow-hidden">
                <Panel className="relative z-20 px-4 py-3 flex-1 min-h-0 flex flex-col">
                    <TranscriptionRunBar
                        isRunning={isRunning}
                        runStatePath={props.data.runStatePath}
                        runOptions={runOptions}
                        canOpenRunTranscript={canOpenRunTranscript}
                        statusLabel={stateStatus.label}
                        statusTone={stateStatus.tone}
                        totalChunks={totalChunks}
                        doneChunks={doneChunks}
                        pendingChunks={pendingChunks}
                        errorChunks={errorChunks}
                        progressPercent={progressPercent}
                        onClearSelectedRun={() => void props.actions.onClearSelectedRun()}
                        onSelectRun={(runStatePath) => void props.actions.onSelectRun(runStatePath)}
                        onRefreshRuns={() => void props.actions.onRefreshRuns()}
                        onChooseRunState={() => void props.actions.onChooseRunState()}
                        onOpenRunTranscript={() => void props.actions.onOpenRunTranscript()}
                        onRequestDeleteRun={confirmDialog.requestDeleteRun}
                    />

                    <div className="my-3 border-t border-slate-800/80" />

                    <div className="min-h-0 flex-1">
                        <TranscriptionChunkList
                            chunks={mergedChunks}
                            canRedo={hasSelectedRun && !isRunning}
                            onRedoChunk={(chunkIndex) =>
                                void props.actions.onRedoChunkAt(chunkIndex)
                            }
                        />
                    </div>
                </Panel>

                <div className="shrink-0">
                    <LogsPanel
                        title="System trace"
                        logs={props.data.logs}
                        onClear={() => void props.actions.onClearLogs()}
                        heightClassName="h-36"
                        collapsible
                        defaultCollapsed
                        autoExpandOnError
                    />
                </div>
            </div>

            <ConfirmDialog
                open={confirmDialog.confirmState.kind !== 'none'}
                title={confirmDialog.dialog.title}
                description={confirmDialog.dialog.description}
                details={
                    confirmDialog.confirmState.kind !== 'none' ? (
                        <div className="break-words">{confirmDialog.confirmState.runStatePath}</div>
                    ) : undefined
                }
                cancelLabel="Cancel"
                confirmLabel={confirmDialog.dialog.confirmLabel}
                confirmPendingLabel={confirmDialog.dialog.confirmLabel}
                confirmVariant="danger"
                pending={confirmDialog.confirmPending}
                disableCancelWhenPending
                onConfirm={() => void confirmDialog.onConfirmDialog()}
                onCancel={confirmDialog.closeConfirmDialog}
            />

            <ConfirmDialog
                open={resumeFailedPath !== null}
                title="Resume non recuperabile"
                description="Il run state selezionato è mancante o corrotto e non è possibile riprendere la trascrizione. Vuoi scartarlo e avviare un nuovo run da zero con il file e la configurazione correnti?"
                details={
                    resumeFailedPath ? (
                        <div className="break-words">{resumeFailedPath}</div>
                    ) : undefined
                }
                cancelLabel="Annulla"
                confirmLabel="Forza nuovo run"
                confirmVariant="danger"
                onConfirm={handleConfirmForceRestart}
                onCancel={() => setResumeFailedPath(null)}
            />
        </div>
    );
}
