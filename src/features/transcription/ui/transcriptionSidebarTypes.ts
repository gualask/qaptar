import type { SupportedTranscriptionModel } from '@/features/transcription/model/transcriptionTypes';
import type { ModelDownloadProgress } from '@/types';

export type TranscriptionSidebarData = {
    supportedModels: SupportedTranscriptionModel[];
    modelRepoId: string;
    modelRevision: string;
    language: string;
    returnTimestamps: boolean;
    persistAsDefaults: boolean;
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
    modelDownload: ModelDownloadProgress | null;
    isRunning: boolean;
};

export type TranscriptionSidebarActions = {
    onSelectModel: (next: { repoId: string; revision: string }) => void;
    onChangeLanguage: (next: string) => void;
    onChangeReturnTimestamps: (next: boolean) => void;
    onChangePersistAsDefaults: (next: boolean) => void;
    onReleaseResources: () => void;
    onCleanOldRuns: () => void;
    onChangeCpuThreads: (next: number) => void;
    onChangeChunkLenS: (next: number) => void;
    onChangeOverlapS: (next: number) => void;
    onChangeParakeetTdt: (patch: Partial<TranscriptionSidebarData['parakeetTdt']>) => void;
};
