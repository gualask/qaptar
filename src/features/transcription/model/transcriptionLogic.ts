import type { TranscriptionChunkEvent } from "@/types";
import type { TranscriptionOptionsPatch } from "@/shared/api";

import type { TranscriptionConfigDraft, RunStateSummary } from "./transcriptionTypes";

type Success<T> = { ok: true; value: T };
type Failure = { ok: false; error: string };

export function appendLiveChunk(
  current: TranscriptionChunkEvent[],
  nextChunk: TranscriptionChunkEvent,
  limit: number,
): TranscriptionChunkEvent[] {
  const next = current.filter((chunk) => chunk.chunk_index !== nextChunk.chunk_index);
  const insertAt = next.findIndex((chunk) => chunk.chunk_index < nextChunk.chunk_index);
  if (insertAt === -1) {
    next.push(nextChunk);
  } else {
    next.splice(insertAt, 0, nextChunk);
  }
  if (next.length > limit) {
    return next.slice(0, limit);
  }
  return next;
}

export function parseOverridesJson(
  overridesJson: string,
): Success<TranscriptionOptionsPatch> | Failure {
  const raw = overridesJson.trim();
  if (!raw) return { ok: true, value: {} };

  try {
    const parsed = JSON.parse(raw);
    if (parsed == null) return { ok: true, value: {} };
    if (typeof parsed !== "object" || Array.isArray(parsed)) {
      return { ok: false, error: "Overrides must be a JSON object (e.g. {})." };
    }
    return { ok: true, value: parsed };
  } catch {
    return { ok: false, error: "Overrides is not valid JSON." };
  }
}

export function prepareRunMutationInput(
  runStatePath: string,
  overridesJson: string,
): Success<{ runPath: string; overrides: TranscriptionOptionsPatch }> | Failure {
  const runPath = runStatePath.trim();
  if (!runPath) {
    return { ok: false, error: "Run state path is required." };
  }

  const parsedOverrides = parseOverridesJson(overridesJson);
  if (!parsedOverrides.ok) {
    return parsedOverrides;
  }

  return {
    ok: true,
    value: {
      runPath,
      overrides: parsedOverrides.value,
    },
  };
}

export function parseStartFromChunk(value: string): Success<number | null> | Failure {
  const raw = value.trim();
  if (raw.length === 0) {
    return { ok: true, value: null };
  }

  const parsed = Number.parseInt(raw, 10);
  if (!Number.isFinite(parsed)) {
    return { ok: false, error: "Start from chunk must be a number." };
  }

  return { ok: true, value: parsed };
}

export function parseRedoChunkIndex(value: string): Success<number> | Failure {
  const parsed = Number.parseInt(value.trim(), 10);
  if (!Number.isFinite(parsed)) {
    return { ok: false, error: "Chunk index must be a number." };
  }

  return { ok: true, value: parsed };
}

export function hasExistingRun(summary: RunStateSummary | null): boolean {
  return (summary?.totalChunks ?? 0) > 0;
}

export function canStartTranscription(
  isRunning: boolean,
  draft: TranscriptionConfigDraft,
): boolean {
  return !isRunning && draft.wavPath != null && draft.modelRepoId.trim().length > 0;
}
