import type { OpenDialogOptions, OpenDialogResult, TauriBridge, Unlisten } from '@/infra/bridge';
import type { HardwareCapabilities } from '@/shared/api/system';
import type {
    ParakeetResolution,
    TranscriptionRunChunksResponse,
    TranscriptionRunListResponse,
    TranscriptionSupportedModel,
} from '@/shared/api/transcription';
import type {
    AppSettings,
    LogEntry,
    ProcessInfo,
    RecordingState,
    RenderDeviceInfo,
    TranscriptionState,
} from '@/types';

type CommandHandler = (args?: Record<string, unknown>) => unknown | Promise<unknown>;

const DEFAULT_SETTINGS: AppSettings = {
    output_dir: null,
    profile: 'standard',
    capture_mode: { type: 'SystemMix' },
    mic_mode: 'off',
    render_gain_db: 0,
    mic_gain_db: 0,
    render_device_id: null,
    transcription_defaults: {
        model_repo_id: 'nvidia/parakeet-tdt-0.6b-v2',
        model_revision: null,
        language: null,
        return_timestamps: true,
        cpu_threads: 4,
        chunk_len_s: 30,
        overlap_s: 1,
        parakeet_tdt: {
            skip_low_level_enabled: true,
            skip_low_level_rms_threshold: -50,
            skip_low_level_peak_abs_threshold: 0.005,
            drop_punct_only: true,
            encoder_backend: 'auto',
            precision_override: 'auto',
        },
    },
};

const DEFAULT_HARDWARE: HardwareCapabilities = {
    os: 'mac_os',
    arch: 'aarch64',
    has_avx2: false,
    has_avx_vnni: false,
    has_avx512_vnni: false,
    apple_silicon: true,
};

const DEFAULT_RECORDING_STATE: RecordingState = { type: 'Idle' };
const DEFAULT_TRANSCRIPTION_STATE: TranscriptionState = { type: 'Idle' };

const DEFAULT_PROCESSES: ProcessInfo[] = [
    { pid: 101, name: 'Google Chrome', exe_path: '/Applications/Google Chrome.app' },
    { pid: 102, name: 'Spotify', exe_path: '/Applications/Spotify.app' },
    { pid: 103, name: 'Zoom', exe_path: '/Applications/zoom.us.app' },
    { pid: 104, name: 'Slack', exe_path: '/Applications/Slack.app' },
];

const DEFAULT_RENDER_DEVICES: RenderDeviceInfo[] = [
    {
        id: 'dev-1',
        name: 'MacBook Pro Speakers',
        is_default: true,
        is_default_communications: true,
    },
    { id: 'dev-2', name: 'External Display', is_default: false, is_default_communications: false },
];

const DEFAULT_SUPPORTED_MODELS: TranscriptionSupportedModel[] = [
    {
        id: 'parakeet-tdt-0.6b-v2',
        label: 'Parakeet TDT 0.6B v2',
        sublabel: 'Fast English transcription',
        model_kind: 'parakeet_tdt',
        model_repo_id: 'nvidia/parakeet-tdt-0.6b-v2',
        model_revision: null,
    },
    {
        id: 'whisper-large-v3-turbo',
        label: 'Whisper Large v3 Turbo',
        sublabel: 'High quality multilingual',
        model_kind: 'whisper',
        model_repo_id: 'openai/whisper-large-v3-turbo',
        model_revision: null,
    },
];

const DEFAULT_RUN_LIST: TranscriptionRunListResponse = { items: [], skipped_corrupted: 0 };
const EMPTY_LOGS: LogEntry[] = [];
const EMPTY_RUN_CHUNKS: TranscriptionRunChunksResponse = {
    wav_path: '',
    total_chunks: 0,
    done_chunks: 0,
    pending_chunks: 0,
    error_chunks: 0,
    chunks: [],
};

type State = {
    settings: AppSettings;
    recordingState: RecordingState;
    transcriptionState: TranscriptionState;
};

const state: State = {
    settings: structuredClone(DEFAULT_SETTINGS),
    recordingState: DEFAULT_RECORDING_STATE,
    transcriptionState: DEFAULT_TRANSCRIPTION_STATE,
};

const eventListeners = new Map<string, Set<(payload: unknown) => void>>();

function emit(event: string, payload: unknown): void {
    const listeners = eventListeners.get(event);
    if (!listeners) return;
    for (const handler of listeners) handler(payload);
}

const commandHandlers: Record<string, CommandHandler> = {
    // app
    app_get_platform: () => 'macos',
    app_resolve_output_dir: (args) =>
        ((args?.outDir as string | null) ?? null) || '/Users/dev/Recordings',
    app_quit: () => undefined,

    // system
    system_get_hardware_capabilities: () => DEFAULT_HARDWARE,

    // settings
    settings_get: () => state.settings,
    settings_reset: () => {
        state.settings = structuredClone(DEFAULT_SETTINGS);
        return state.settings;
    },
    settings_set_profile: (args) => {
        state.settings.profile = args?.profile as AppSettings['profile'];
    },
    settings_set_mic_mode: (args) => {
        state.settings.mic_mode = args?.micMode as AppSettings['mic_mode'];
    },
    settings_set_output_dir: (args) => {
        state.settings.output_dir = (args?.outputDir as string | null) ?? null;
    },
    settings_set_capture_mode: (args) => {
        state.settings.capture_mode = args?.mode as AppSettings['capture_mode'];
    },
    settings_set_gains_db: (args) => {
        state.settings.render_gain_db = args?.renderGainDb as number;
        state.settings.mic_gain_db = args?.micGainDb as number;
    },
    settings_set_render_device_id: (args) => {
        state.settings.render_device_id = (args?.renderDeviceId as string | null) ?? null;
    },
    settings_set_transcription_defaults: (args) => {
        state.settings.transcription_defaults =
            (args?.args as AppSettings['transcription_defaults']) ??
            state.settings.transcription_defaults;
    },

    // recording
    recording_subscribe_state: () => {
        queueMicrotask(() => emit('qaptar://recording-state', state.recordingState));
    },
    recording_subscribe_logs: () => {
        queueMicrotask(() => emit('qaptar://recording-logs-snapshot', EMPTY_LOGS));
    },
    recording_set_meter_enabled: () => undefined,
    recording_set_gains_db: () => undefined,
    recording_set_debug_log_enabled: () => undefined,
    recording_clear_logs: () => undefined,
    recording_reset: () => {
        state.recordingState = { type: 'Idle' };
        emit('qaptar://recording-state', state.recordingState);
    },
    recording_start: () => {
        const path = '/Users/dev/Recordings/mock.wav';
        state.recordingState = { type: 'Starting', path };
        emit('qaptar://recording-state', state.recordingState);
        setTimeout(() => {
            state.recordingState = { type: 'Recording', path, started_at_ms: Date.now() };
            emit('qaptar://recording-state', state.recordingState);
        }, 250);
        return path;
    },
    recording_stop: () => {
        state.recordingState = { type: 'Idle' };
        emit('qaptar://recording-state', state.recordingState);
    },
    recording_force_stop: () => {
        state.recordingState = {
            type: 'Error',
            message: 'Recording force-stopped in browser mode.',
        };
        emit('qaptar://recording-state', state.recordingState);
    },

    // transcription
    transcription_resolve_parakeet_choice: (): ParakeetResolution => ({
        precision: 'quality',
        reason: 'apple_silicon_coreml',
        capabilities: DEFAULT_HARDWARE,
    }),
    transcription_subscribe_state: () => {
        queueMicrotask(() => emit('qaptar://transcription-state', state.transcriptionState));
    },
    transcription_subscribe_logs: () => {
        queueMicrotask(() => emit('qaptar://transcription-logs-snapshot', EMPTY_LOGS));
    },
    transcription_clear_logs: () => undefined,
    transcription_compute_run_state_path: () => '/Users/dev/runs/run-mock.json',
    transcription_start: () => '/Users/dev/runs/run-mock.json',
    transcription_get_run_chunks: () => EMPTY_RUN_CHUNKS,
    transcription_list_runs: () => DEFAULT_RUN_LIST,
    transcription_delete_run: () => undefined,
    transcription_clean_old_runs: () => 0,
    transcription_resume: () => undefined,
    transcription_redo_chunk: () => undefined,
    transcription_cancel: () => {
        state.transcriptionState = { type: 'Idle' };
        emit('qaptar://transcription-state', state.transcriptionState);
    },
    transcription_get_runs_dir: () => '/Users/dev/runs',
    transcription_release_resources: () => undefined,
    transcription_list_supported_models: () => DEFAULT_SUPPORTED_MODELS,

    // wav
    wav_repair_in_place: () => undefined,

    // windows
    windows_list_processes: () => DEFAULT_PROCESSES,
    windows_list_active_audio_session_pids: () => [101, 102],
    windows_list_render_devices: () => DEFAULT_RENDER_DEVICES,
};

export type BrowserBridgeOverrides = {
    commands?: Partial<Record<string, CommandHandler>>;
    initialState?: Partial<State>;
};

export function applyBrowserBridgeOverrides(overrides: BrowserBridgeOverrides): void {
    if (overrides.commands) {
        for (const [name, handler] of Object.entries(overrides.commands)) {
            if (handler) commandHandlers[name] = handler;
        }
    }
    if (overrides.initialState?.settings) state.settings = overrides.initialState.settings;
    if (overrides.initialState?.recordingState)
        state.recordingState = overrides.initialState.recordingState;
    if (overrides.initialState?.transcriptionState)
        state.transcriptionState = overrides.initialState.transcriptionState;
}

export function emitBridgeEvent(event: string, payload: unknown): void {
    emit(event, payload);
}

export function setBrowserRecordingState(next: RecordingState): void {
    state.recordingState = next;
    emit('qaptar://recording-state', next);
}

export function setBrowserTranscriptionState(next: TranscriptionState): void {
    state.transcriptionState = next;
    emit('qaptar://transcription-state', next);
}

export const browserBridge: TauriBridge = {
    async invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
        const handler = commandHandlers[cmd];
        if (!handler) {
            console.warn(`[browser-bridge] unhandled invoke: ${cmd}`, args);
            return undefined as T;
        }
        return (await handler(args)) as T;
    },

    async listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
        let set = eventListeners.get(event);
        if (!set) {
            set = new Set();
            eventListeners.set(event, set);
        }
        const wrapped = (payload: unknown) => handler(payload as T);
        set.add(wrapped);
        return () => {
            set?.delete(wrapped);
        };
    },

    async openDialog(options: OpenDialogOptions): Promise<OpenDialogResult> {
        if (options.directory) return '/Users/dev/Recordings';
        if (options.filters?.some((f) => f.extensions.includes('wav'))) {
            return '/Users/dev/Recordings/sample.wav';
        }
        if (options.filters?.some((f) => f.extensions.includes('json'))) {
            return '/Users/dev/runs/run-mock.json';
        }
        return null;
    },

    async openPath(path: string): Promise<void> {
        console.info(`[browser-bridge] openPath: ${path}`);
    },

    async windowHide(): Promise<void> {
        console.info('[browser-bridge] windowHide');
    },

    async windowIsVisible(): Promise<boolean> {
        return true;
    },

    async windowIsMinimized(): Promise<boolean> {
        return false;
    },

    async windowOnFocusChanged(): Promise<Unlisten> {
        return () => {};
    },

    async windowOnResized(): Promise<Unlisten> {
        return () => {};
    },
};
