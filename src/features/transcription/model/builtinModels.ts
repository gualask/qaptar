export type BuiltinTranscriptionModelId =
  | "tiny"
  | "base"
  | "small"
  | "medium"
  | "large-v3";

export type BuiltinTranscriptionModel = {
  id: BuiltinTranscriptionModelId;
  label: string;
  sublabel: string;
  repoId: string;
  revision: string | null;
};

export const BUILTIN_TRANSCRIPTION_MODELS: readonly BuiltinTranscriptionModel[] = [
  {
    id: "tiny",
    label: "Tiny",
    sublabel: "Fastest, lowest quality",
    repoId: "onnx-community/whisper-tiny-ONNX",
    revision: null,
  },
  {
    id: "base",
    label: "Base",
    sublabel: "Fast, balanced",
    repoId: "onnx-community/whisper-base-ONNX",
    revision: null,
  },
  {
    id: "small",
    label: "Small",
    sublabel: "Better quality, slower",
    repoId: "onnx-community/whisper-small-ONNX",
    revision: null,
  },
  {
    id: "medium",
    label: "Medium",
    sublabel: "High quality, heavy on CPU",
    repoId: "onnx-community/whisper-medium-ONNX",
    revision: null,
  },
  {
    id: "large-v3",
    label: "Large v3",
    sublabel: "Best quality, very heavy",
    repoId: "onnx-community/whisper-large-v3-ONNX",
    revision: null,
  },
] as const;

export function builtinModelById(id: string): BuiltinTranscriptionModel | null {
  for (const m of BUILTIN_TRANSCRIPTION_MODELS) {
    if (m.id === id) return m;
  }
  return null;
}

export function builtinModelIdFromRepoId(repoId: string): BuiltinTranscriptionModelId | null {
  const trimmed = repoId.trim();
  for (const m of BUILTIN_TRANSCRIPTION_MODELS) {
    if (m.repoId === trimmed) return m.id;
  }
  return null;
}

