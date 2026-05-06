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
import { mergeSortedLogs } from './useAppScopedUiLogs';

type TranscriptionModel = ReturnType<typeof useTranscription>;

export function toTranscriptionSidebarData(
    transcription: TranscriptionModel,
): TranscriptionSidebarData {
    return {
        supportedModels: transcription.supportedModels,
        modelRepoId: transcription.draft.modelRepoId,
        modelRevision: transcription.draft.modelRevision,
        language: transcription.draft.language,
        returnTimestamps: transcription.draft.returnTimestamps,
        persistAsDefaults: transcription.persistAsDefaults,
        cpuThreads: transcription.draft.cpuThreads,
        chunkLenS: transcription.draft.chunkLenS,
        overlapS: transcription.draft.overlapS,
        parakeetTdt: transcription.draft.parakeetTdt,
        modelDownload: transcription.modelDownload,
        isRunning: transcription.isRunning,
    };
}

export function toTranscriptionSidebarActions(
    transcriptionActions: TranscriptionModel['actions'],
): TranscriptionSidebarActions {
    return {
        onSelectModel: (next) => {
            transcriptionActions.setModelRepoId(next.repoId);
            transcriptionActions.setModelRevision(next.revision);
        },
        onChangeLanguage: transcriptionActions.setLanguage,
        onChangeReturnTimestamps: transcriptionActions.setReturnTimestamps,
        onChangePersistAsDefaults: transcriptionActions.setPersistAsDefaults,
        onReleaseResources: transcriptionActions.releaseResources,
        onCleanOldRuns: transcriptionActions.cleanOldRuns,
        onChangeCpuThreads: transcriptionActions.setCpuThreads,
        onChangeChunkLenS: transcriptionActions.setChunkLenS,
        onChangeOverlapS: transcriptionActions.setOverlapS,
        onChangeParakeetTdt: transcriptionActions.setParakeetTdt,
    };
}

export function toTranscriptionMainData(
    transcription: TranscriptionModel,
    transcriptionUiLogs: LogEntry[],
): TranscriptionMainData {
    return {
        state: transcription.state,
        progress: transcription.progress,
        runStatePath: transcription.runStatePath,
        logs: mergeSortedLogs(transcription.logs, transcriptionUiLogs),
        canStart: transcription.canStart,
        selectedWavPath: transcription.draft.wavPath,
        liveChunks: transcription.liveChunks,
        runSummary: transcription.runSummary,
        runs: transcription.runs,
    };
}

export function toTranscriptionMainActions(args: {
    transcriptionActions: TranscriptionModel['actions'];
    clearTranscriptionUiLogs: () => void;
}): TranscriptionMainActions {
    return {
        onStart: args.transcriptionActions.start,
        onCancel: args.transcriptionActions.cancel,
        onChooseInputWav: args.transcriptionActions.chooseWav,
        onClearSelectedRun: () => args.transcriptionActions.setRunStatePath(null),
        onOpenOutputDir: args.transcriptionActions.openOutputDir,
        onOpenRunTranscript: args.transcriptionActions.openRunTranscript,
        onChooseRunState: args.transcriptionActions.chooseRunState,
        onClearLogs: () => {
            args.clearTranscriptionUiLogs();
            void args.transcriptionActions.clearLogs();
        },
        onResume: args.transcriptionActions.resume,
        onRedoChunkAt: args.transcriptionActions.redoChunkAt,
        onRefreshRuns: args.transcriptionActions.refreshRuns,
        onSelectRun: args.transcriptionActions.selectRun,
        onDeleteRun: args.transcriptionActions.deleteRun,
    };
}
