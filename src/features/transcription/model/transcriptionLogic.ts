import type { TranscriptionChunkEvent } from "@/types";

import type { TranscriptionConfigDraft } from "./transcriptionTypes";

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

export function prepareRunMutationInput(
  runStatePath: string,
): Success<{ runPath: string }> | Failure {
  const runPath = runStatePath.trim();
  if (!runPath) {
    return { ok: false, error: "Run state path is required." };
  }

  return {
    ok: true,
    value: {
      runPath,
    },
  };
}

export function parseRedoChunkIndex(value: string): Success<number> | Failure {
  const parsed = Number.parseInt(value.trim(), 10);
  if (!Number.isFinite(parsed)) {
    return { ok: false, error: "Chunk index must be a number." };
  }

  return { ok: true, value: parsed };
}

export function canStartTranscription(
  isRunning: boolean,
  draft: TranscriptionConfigDraft,
): boolean {
  return !isRunning && draft.wavPath != null && draft.modelRepoId.trim().length > 0;
}
