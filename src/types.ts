export type AudioProfileId = 'speech' | 'standard' | 'studio';
export type MicModeId = 'off' | 'on' | 'auto';

export const AUDIO_PROFILE_IDS: readonly AudioProfileId[] = [
    'speech',
    'standard',
    'studio',
] as const;

export const MIC_MODE_IDS: readonly MicModeId[] = ['off', 'on', 'auto'] as const;

export function isAudioProfileId(value: unknown): value is AudioProfileId {
    return typeof value === 'string' && (AUDIO_PROFILE_IDS as readonly string[]).includes(value);
}

export function isMicModeId(value: unknown): value is MicModeId {
    return typeof value === 'string' && (MIC_MODE_IDS as readonly string[]).includes(value);
}

export type AppSelector =
    | { type: 'ByExePath'; exe_path: string }
    | { type: 'ByName'; name: string };

export type CaptureMode = { type: 'SystemMix' } | { type: 'App'; selected_app: AppSelector | null };

export type AppSettings = {
    output_dir: string | null;
    profile: AudioProfileId | string;
    capture_mode: CaptureMode;
    mic_mode: MicModeId | string;
    render_gain_db: number;
    mic_gain_db: number;
    render_device_id: string | null;
    transcription_defaults: {
        model_repo_id: string;
        model_revision: string | null;
        language: string | null;
        return_timestamps: boolean;
        cpu_threads: number;
        chunk_len_s: number;
        overlap_s: number;
        parakeet_tdt: {
            skip_low_level_enabled: boolean;
            skip_low_level_rms_threshold: number;
            skip_low_level_peak_abs_threshold: number;
            drop_punct_only: boolean;
            encoder_backend: 'auto' | 'cpu_only' | string;
            precision_override: 'auto' | 'quality' | 'balanced' | string;
        };
    };
};

export type ProcessInfo = {
    pid: number;
    name: string;
    exe_path: string | null;
};

export type RenderDeviceInfo = {
    id: string;
    name: string;
    is_default: boolean;
    is_default_communications: boolean;
};

export type LogEntry = {
    ts_ms: number;
    level: 'info' | 'error' | string;
    message: string;
    path?: string | null;
};

export type LevelMeterSource = 'output' | 'mic';

export type LevelMeterSample = {
    source: LevelMeterSource;
    ts_ms: number;
    rms_dbfs: number;
    peak_dbfs: number;
};

export type RecordingState =
    | { type: 'Idle' }
    | { type: 'Starting'; path: string }
    | { type: 'Recording'; path: string; started_at_ms: number }
    | { type: 'Stopping'; path: string; requested_at_ms: number }
    | { type: 'Error'; message: string };

export type Segment = {
    t0_s: number;
    t1_s: number;
    text: string;
};

export type Transcript = {
    text: string;
    segments: Segment[] | null;
};

export type TranscriptionProgress = {
    done_chunks: number;
    total_chunks: number;
    percent: number;
};

export type TranscriptionChunkEvent = {
    chunk_index: number;
    status: 'pending' | 'done' | 'error' | string;
    text: string;
    error?: string | null;
};

export type TranscriptionState =
    | { type: 'Idle' }
    | {
          type: 'Running';
          wav_path: string;
          progress: TranscriptionProgress;
          cancel_requested: boolean;
      }
    | { type: 'Completed'; wav_path: string; transcript: Transcript }
    | { type: 'Cancelled'; wav_path: string }
    | { type: 'Error'; wav_path: string | null; message: string };

export type ModelDownloadProgress = {
    filename: string;
    current_size: number;
    total_size: number;
    percent: number;
    done: boolean;
};
