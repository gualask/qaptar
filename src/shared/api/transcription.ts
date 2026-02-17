import { invoke } from "@tauri-apps/api/core";

import type { LogEntry, ModelDownloadProgress, TranscriptionState } from "@/types";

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
    encoder_backend: "auto" | "cpu_only";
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
    encoder_backend?: "auto" | "cpu_only";
  };
};

export function transcriptionGetState() {
  return invoke<TranscriptionState>("transcription_get_state");
}

export function transcriptionGetLogs() {
  return invoke<LogEntry[]>("transcription_get_logs");
}

export function transcriptionClearLogs() {
  return invoke<void>("transcription_clear_logs");
}

export function transcriptionComputeRunStatePath(args: TranscriptionStartArgs) {
  return invoke<string>("transcription_compute_run_state_path", { args });
}

export function transcriptionStart(args: TranscriptionStartArgs) {
  return invoke<string>("transcription_start", { args });
}

export type TranscriptionChunkSummary = {
  index: number;
  status: "pending" | "done" | "error";
  has_result: boolean;
  error: string | null;
};

export type TranscriptionRunStateSummary = {
  wav_path: string;
  schema_version: number;
  total_chunks: number;
  done_chunks: number;
  error_chunks: number;
  pending_chunks: number;
  chunks: TranscriptionChunkSummary[];
};

export function transcriptionGetRunStateSummary(runStatePath: string) {
  return invoke<TranscriptionRunStateSummary>("transcription_get_run_state_summary", {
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
  return invoke<TranscriptionRunListResponse>("transcription_list_runs", {
    args: { limit: args.limit },
  });
}

export function transcriptionDeleteRun(runStatePath: string) {
  return invoke<void>("transcription_delete_run", { args: { run_state_path: runStatePath } });
}

export function transcriptionCleanOldRuns(keep: number) {
  return invoke<number>("transcription_clean_old_runs", { args: { keep } });
}

export function transcriptionResume(args: {
  run_state_path: string;
  overrides: TranscriptionOptionsPatch;
  start_from_chunk: number | null;
}) {
  return invoke<void>("transcription_resume", { args });
}

export function transcriptionRedoChunk(args: {
  run_state_path: string;
  chunk_index: number;
  overrides: TranscriptionOptionsPatch;
}) {
  return invoke<void>("transcription_redo_chunk", { args });
}

export function transcriptionCancel() {
  return invoke<void>("transcription_cancel");
}

export function transcriptionGetRunsDir() {
  return invoke<string>("transcription_get_runs_dir");
}

export function transcriptionReleaseResources() {
  return invoke<void>("transcription_release_resources");
}

export function transcriptionListSupportedModels() {
  return invoke<TranscriptionSupportedModel[]>("transcription_list_supported_models");
}

export const TRANSCRIPTION_EVENTS = {
  state: "qaptar://transcription-state",
  progress: "qaptar://transcription-progress",
  modelDownload: "qaptar://transcription-model-download",
  log: "qaptar://transcription-log",
  chunk: "qaptar://transcription-chunk",
} as const;

export type { ModelDownloadProgress };
