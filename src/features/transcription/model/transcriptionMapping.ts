import type {
    TranscriptionRunChunksResponse,
    TranscriptionRunListItem,
    TranscriptionSupportedModel,
} from '@/shared/api';

import type {
    RunListItem,
    RunStateSummary,
    SupportedTranscriptionModel,
} from './transcriptionTypes';

export function mapRunChunksResponse(summary: TranscriptionRunChunksResponse): RunStateSummary {
    return {
        wavPath: summary.wav_path,
        totalChunks: summary.total_chunks,
        doneChunks: summary.done_chunks,
        errorChunks: summary.error_chunks,
        pendingChunks: summary.pending_chunks,
        chunks: summary.chunks.map((chunk) => ({
            index: chunk.chunk_index,
            status: chunk.status,
            text: chunk.text,
            error: chunk.error,
        })),
    };
}

export function mapRunListItem(item: TranscriptionRunListItem): RunListItem {
    return {
        runStatePath: item.run_state_path,
        wavPath: item.wav_path,
        modelRepoId: item.model_repo_id,
        modelRevision: item.model_revision,
        language: item.language,
        returnTimestamps: item.return_timestamps,
        totalChunks: item.total_chunks,
        doneChunks: item.done_chunks,
        pendingChunks: item.pending_chunks,
        errorChunks: item.error_chunks,
    };
}

export function mapSupportedModel(model: TranscriptionSupportedModel): SupportedTranscriptionModel {
    return {
        id: model.id,
        label: model.label,
        sublabel: model.sublabel,
        kind: model.model_kind,
        repoId: model.model_repo_id,
        revision: model.model_revision ?? '',
    };
}
