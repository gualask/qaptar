import { useCallback, useState } from "react";

import type { ModelDownloadProgress, TranscriptionChunkEvent, TranscriptionProgress, TranscriptionState } from "@/types";
import { TRANSCRIPTION_EVENTS } from "@/shared/api";
import { useTauriEvent } from "@/shared/hooks/useTauriEvent";

import { LIVE_CHUNKS_LIMIT } from "./transcriptionTypes";
import { appendLiveChunk } from "./transcriptionLogic";

export function useTranscriptionEvents() {
  const [state, setState] = useState<TranscriptionState | null>(null);
  const [progress, setProgress] = useState<TranscriptionProgress | null>(null);
  const [modelDownload, setModelDownload] = useState<ModelDownloadProgress | null>(null);
  const [liveChunks, setLiveChunks] = useState<TranscriptionChunkEvent[]>([]);

  useTauriEvent<TranscriptionState>(TRANSCRIPTION_EVENTS.state, (nextState) => {
    setState(nextState);
    if (nextState.type === "Running") setProgress(nextState.progress);
    if (nextState.type === "Completed" || nextState.type === "Cancelled" || nextState.type === "Error") {
      setModelDownload(null);
    }
  });

  useTauriEvent<TranscriptionProgress>(TRANSCRIPTION_EVENTS.progress, setProgress);
  useTauriEvent<ModelDownloadProgress>(TRANSCRIPTION_EVENTS.modelDownload, setModelDownload);
  useTauriEvent<TranscriptionChunkEvent>(TRANSCRIPTION_EVENTS.chunk, (chunkEvent) => {
    setLiveChunks((current) => appendLiveChunk(current, chunkEvent, LIVE_CHUNKS_LIMIT));
  });

  const clearLiveChunks = useCallback(() => {
    setLiveChunks([]);
  }, []);

  return {
    state,
    progress,
    modelDownload,
    liveChunks,
    setState,
    clearLiveChunks,
  };
}
