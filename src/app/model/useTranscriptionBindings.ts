import { useMemo } from 'react';
import type { useTranscription } from '@/features/transcription/model/useTranscription';
import type {
    TranscriptionMainActions,
    TranscriptionMainData,
} from '@/features/transcription/ui/TranscriptionMain';
import type {
    TranscriptionSidebarActions,
    TranscriptionSidebarData,
} from '@/features/transcription/ui/transcriptionSidebarTypes';
import type { LogEntry } from '@/types';
import {
    toTranscriptionMainActions,
    toTranscriptionMainData,
    toTranscriptionSidebarActions,
    toTranscriptionSidebarData,
} from './transcriptionBindingsMappers';

type TranscriptionModel = ReturnType<typeof useTranscription>;

export function useTranscriptionBindings(args: {
    transcription: TranscriptionModel;
    transcriptionUiLogs: LogEntry[];
    clearTranscriptionUiLogs: () => void;
}) {
    const { transcription, transcriptionUiLogs, clearTranscriptionUiLogs } = args;
    const transcriptionActions = transcription.actions;

    const transcriptionSidebarData: TranscriptionSidebarData = useMemo(
        () => toTranscriptionSidebarData(transcription),
        [
            transcription.supportedModels,
            transcription.draft.modelRepoId,
            transcription.draft.modelRevision,
            transcription.draft.language,
            transcription.draft.returnTimestamps,
            transcription.persistAsDefaults,
            transcription.draft.cpuThreads,
            transcription.draft.chunkLenS,
            transcription.draft.overlapS,
            transcription.draft.parakeetTdt,
            transcription.modelDownload,
            transcription.isRunning,
            transcription,
        ],
    );

    const transcriptionSidebarActions: TranscriptionSidebarActions = useMemo(
        () => toTranscriptionSidebarActions(transcriptionActions),
        [transcriptionActions],
    );

    const transcriptionMainData: TranscriptionMainData = useMemo(
        () => toTranscriptionMainData(transcription, transcriptionUiLogs),
        [
            transcription.state,
            transcription.progress,
            transcription.runStatePath,
            transcription.logs,
            transcriptionUiLogs,
            transcription.canStart,
            transcription.draft.wavPath,
            transcription.liveChunks,
            transcription.runSummary,
            transcription.runs,
            transcription,
        ],
    );

    const transcriptionMainActions: TranscriptionMainActions = useMemo(
        () =>
            toTranscriptionMainActions({
                transcriptionActions,
                clearTranscriptionUiLogs,
            }),
        [clearTranscriptionUiLogs, transcriptionActions],
    );

    return {
        transcriptionSidebar: {
            data: transcriptionSidebarData,
            actions: transcriptionSidebarActions,
        },
        transcriptionMain: {
            data: transcriptionMainData,
            actions: transcriptionMainActions,
        },
    };
}
