import { invoke } from '@tauri-apps/api/core';

import type { LogEntry, ModelDownloadProgress, TranscriptionState } from '@/types';
import type { HardwareCapabilities } from './system';

export type TranscriptionStartArgs = {
    wav_path: string;
    model_repo_id: string;
    model_revision: string | null;
    language: string | null;
    return_timestamps: boolean;
    cpu_threads: number;
    chunk_len_s: number;
    overlap_s: number;
    parakeet_tdt: {
        skip_low_level: {
            enabled: boolean;
            rms_threshold: number;
            peak_abs_threshold: number;
        };
        drop_punct_only: boolean;
        encoder_backend: 'auto' | 'cpu_only';
        precision_override: 'auto' | 'quality' | 'balanced';
    } | null;
};

export type ModelRefPatch = {
    repo_id?: string;
    revision?: string | null;
};

export type TranscriptionOptionsPatch = {
    model?: ModelRefPatch;
    language?: string | null;
    return_timestamps?: boolean;
    max_new_tokens?: number;
    parakeet_tdt?: {
        skip_low_level?: {
            enabled?: boolean;
            rms_threshold?: number;
            peak_abs_threshold?: number;
        };
        drop_punct_only?: boolean;
        encoder_backend?: 'auto' | 'cpu_only';
        precision_override?: 'auto' | 'quality' | 'balanced';
    };
};

export type ParakeetEncoderBackend = 'auto' | 'cpu_only';
export type ParakeetPrecisionOverride = 'auto' | 'quality' | 'balanced';
export type ParakeetResolvedPrecision = 'quality' | 'balanced';

export type ParakeetChoiceReason =
    | 'user_override_quality'
    | 'user_override_balanced'
    | 'apple_silicon_coreml'
    | 'mac_intel_cpu'
    | 'windows_cpu'
    | 'linux_cpu'
    | 'other_cpu'
    | 'cpu_only_forced';

export type ParakeetResolution = {
    precision: ParakeetResolvedPrecision;
    reason: ParakeetChoiceReason;
    capabilities: HardwareCapabilities;
};

export function transcriptionResolveParakeetChoice(args: {
    encoder_backend: ParakeetEncoderBackend;
    precision_override: ParakeetPrecisionOverride;
}) {
    return invoke<ParakeetResolution>('transcription_resolve_parakeet_choice', { args });
}

export function transcriptionGetState() {
    return invoke<TranscriptionState>('transcription_get_state');
}

export function transcriptionGetLogs() {
    return invoke<LogEntry[]>('transcription_get_logs');
}

export function transcriptionSubscribeState() {
    return invoke<void>('transcription_subscribe_state');
}

export function transcriptionSubscribeLogs() {
    return invoke<void>('transcription_subscribe_logs');
}

export function transcriptionClearLogs() {
    return invoke<void>('transcription_clear_logs');
}

export function transcriptionComputeRunStatePath(args: TranscriptionStartArgs) {
    return invoke<string>('transcription_compute_run_state_path', { args });
}

export function transcriptionStart(args: TranscriptionStartArgs) {
    return invoke<string>('transcription_start', { args });
}

export type TranscriptionRunChunkItem = {
    chunk_index: number;
    status: 'pending' | 'done' | 'error';
    text: string;
    error: string | null;
};

export type TranscriptionRunChunksResponse = {
    wav_path: string;
    total_chunks: number;
    done_chunks: number;
    pending_chunks: number;
    error_chunks: number;
    chunks: TranscriptionRunChunkItem[];
};

export function transcriptionGetRunChunks(runStatePath: string) {
    return invoke<TranscriptionRunChunksResponse>('transcription_get_run_chunks', {
        args: { run_state_path: runStatePath },
    });
}

export type TranscriptionRunListItem = {
    run_state_path: string;
    wav_path: string;
    model_repo_id: string | null;
    model_revision: string | null;
    language: string | null;
    return_timestamps: boolean;
    total_chunks: number;
    done_chunks: number;
    pending_chunks: number;
    error_chunks: number;
};

export type TranscriptionRunListResponse = {
    items: TranscriptionRunListItem[];
    skipped_corrupted: number;
};

export type TranscriptionSupportedModel = {
    id: string;
    label: string;
    sublabel: string;
    model_kind: string;
    model_repo_id: string;
    model_revision: string | null;
};

export function transcriptionListRuns(args: { limit: number | null }) {
    return invoke<TranscriptionRunListResponse>('transcription_list_runs', {
        args: { limit: args.limit },
    });
}

export function transcriptionDeleteRun(runStatePath: string) {
    return invoke<void>('transcription_delete_run', { args: { run_state_path: runStatePath } });
}

export function transcriptionCleanOldRuns(keep: number) {
    return invoke<number>('transcription_clean_old_runs', { args: { keep } });
}

export function transcriptionResume(args: {
    run_state_path: string;
    overrides: TranscriptionOptionsPatch;
    start_from_chunk: number | null;
}) {
    return invoke<void>('transcription_resume', { args });
}

export function transcriptionRedoChunk(args: {
    run_state_path: string;
    chunk_index: number;
    overrides: TranscriptionOptionsPatch;
}) {
    return invoke<void>('transcription_redo_chunk', { args });
}

export function transcriptionCancel() {
    return invoke<void>('transcription_cancel');
}

export function transcriptionGetRunsDir() {
    return invoke<string>('transcription_get_runs_dir');
}

export function transcriptionReleaseResources() {
    return invoke<void>('transcription_release_resources');
}

export function transcriptionListSupportedModels() {
    return invoke<TranscriptionSupportedModel[]>('transcription_list_supported_models');
}

export const TRANSCRIPTION_EVENTS = {
    state: 'qaptar://transcription-state',
    progress: 'qaptar://transcription-progress',
    modelDownload: 'qaptar://transcription-model-download',
    log: 'qaptar://transcription-log',
    logsSnapshot: 'qaptar://transcription-logs-snapshot',
    chunk: 'qaptar://transcription-chunk',
} as const;

export type { ModelDownloadProgress };
