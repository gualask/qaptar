import type { TranscriptionStartArgs } from '@/shared/api';

export type TranscriptionConfigDraft = {
    wavPath: string | null;
    modelRepoId: string;
    modelRevision: string;
    language: string;
    returnTimestamps: boolean;
    cpuThreads: number;
    chunkLenS: number;
    overlapS: number;
    parakeetTdt: {
        skipLowLevelEnabled: boolean;
        skipLowLevelRmsThreshold: number;
        skipLowLevelPeakAbsThreshold: number;
        dropPunctOnly: boolean;
        encoderBackend: 'auto' | 'cpu_only';
        precisionOverride: 'auto' | 'quality' | 'balanced';
    };
};

export type TranscriptionDefaults = {
    modelRepoId: string;
    modelRevision: string;
    language: string;
    returnTimestamps: boolean;
    cpuThreads: number;
    chunkLenS: number;
    overlapS: number;
    parakeetTdt: {
        skipLowLevelEnabled: boolean;
        skipLowLevelRmsThreshold: number;
        skipLowLevelPeakAbsThreshold: number;
        dropPunctOnly: boolean;
        encoderBackend: 'auto' | 'cpu_only';
        precisionOverride: 'auto' | 'quality' | 'balanced';
    };
};
export type ChunkUiStatus = 'pending' | 'done' | 'error';

export type RunStateSummary = {
    wavPath: string;
    totalChunks: number;
    doneChunks: number;
    errorChunks: number;
    pendingChunks: number;
    chunks: { index: number; status: ChunkUiStatus; text: string; error: string | null }[];
};

export type RunListItem = {
    runStatePath: string;
    wavPath: string;
    modelRepoId: string | null;
    modelRevision: string | null;
    language: string | null;
    returnTimestamps: boolean;
    totalChunks: number;
    doneChunks: number;
    pendingChunks: number;
    errorChunks: number;
};

export type SupportedTranscriptionModel = {
    id: string;
    label: string;
    sublabel: string;
    kind: string;
    repoId: string;
    revision: string;
};

export const DEFAULT_MODEL_REPO_ID = 'istupakov/parakeet-tdt-0.6b-v3-onnx';
export const RUNS_LIMIT = 8;
export const LIVE_CHUNKS_LIMIT = 10_000;

function trimToNull(value: string): string | null {
    const trimmed = value.trim();
    return trimmed.length === 0 ? null : trimmed;
}

export function startArgsFromDraft(draft: TranscriptionConfigDraft): TranscriptionStartArgs | null {
    if (!draft.wavPath) return null;
    return {
        wav_path: draft.wavPath,
        model_repo_id: draft.modelRepoId.trim(),
        model_revision: trimToNull(draft.modelRevision),
        language: trimToNull(draft.language),
        return_timestamps: draft.returnTimestamps,
        cpu_threads: draft.cpuThreads,
        chunk_len_s: draft.chunkLenS,
        overlap_s: draft.overlapS,
        parakeet_tdt: {
            skip_low_level: {
                enabled: draft.parakeetTdt.skipLowLevelEnabled,
                rms_threshold: draft.parakeetTdt.skipLowLevelRmsThreshold,
                peak_abs_threshold: draft.parakeetTdt.skipLowLevelPeakAbsThreshold,
            },
            drop_punct_only: draft.parakeetTdt.dropPunctOnly,
            encoder_backend: draft.parakeetTdt.encoderBackend,
            precision_override: draft.parakeetTdt.precisionOverride,
        },
    };
}
