import type { TranscriptionStartArgs } from "@/shared/api";

export type TranscriptionConfigDraft = {
  wavPath: string | null;
  modelRepoId: string;
  modelRevision: string;
  language: string;
  returnTimestamps: boolean;
};

export type TranscriptionDefaults = {
  modelRepoId: string;
  modelRevision: string;
  language: string;
  returnTimestamps: boolean;
};

export type ResumeRedoDraft = {
  runStatePath: string;
  startFromChunk: string;
  redoChunkIndex: string;
  overridesJson: string;
};

export type ChunkUiStatus = "pending" | "done" | "error";

export type RunStateSummary = {
  wavPath: string;
  totalChunks: number;
  doneChunks: number;
  errorChunks: number;
  pendingChunks: number;
  chunks: { index: number; status: ChunkUiStatus; error: string | null }[];
};

export type RunListItem = {
  runStatePath: string;
  wavPath: string;
  fileModifiedUnixMs: number;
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

export const DEFAULT_MODEL_REPO_ID = "onnx-community/whisper-tiny-ONNX";
export const RUNS_LIMIT = 8;
export const LIVE_CHUNKS_LIMIT = 200;

export const DEFAULT_RESUME_REDO: ResumeRedoDraft = {
  runStatePath: "",
  startFromChunk: "",
  redoChunkIndex: "0",
  overridesJson: "{}",
};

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
  };
}

export function withFinalTxtExtension(runStatePath: string) {
  const trimmed = runStatePath.trim();
  if (!trimmed) return "";
  if (!trimmed.includes(".")) return `${trimmed}.final.txt`;
  return trimmed.replace(/\.[^./\\]+$/, ".final.txt");
}
