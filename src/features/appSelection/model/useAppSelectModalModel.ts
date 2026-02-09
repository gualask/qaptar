import { useCallback, useEffect, useMemo, useState } from "react";

import type { AppSelection, RecordingState } from "@/types";

type Phase = "select" | "waiting";

function hasSelection(sel: AppSelection | null) {
  if (!sel) return false;
  return sel.pid != null || sel.exe_path != null || sel.name != null;
}

function selectionLabel(sel: AppSelection | null) {
  if (!sel) return "None";
  if (sel.name) return sel.name;
  if (sel.exe_path) return sel.exe_path;
  if (sel.pid != null) return `pid ${sel.pid}`;
  return "Unknown";
}

export function useAppSelectModalModel(props: {
  open: boolean;
  recordingState: RecordingState | null;
  initialSelection?: AppSelection | null;
  onClose: () => void;
  onStart: (selection: AppSelection) => Promise<void>;
  onCancel: () => void;
}) {
  const { open, recordingState, initialSelection, onCancel, onClose, onStart } = props;

  const [phase, setPhase] = useState<Phase>("select");
  const [selection, setSelection] = useState<AppSelection | null>(initialSelection ?? null);

  const stateType = recordingState?.type ?? null;
  const waiting = phase === "waiting";

  useEffect(() => {
    if (!open) return;
    if (stateType === "Recording") {
      setPhase("select");
      onClose();
    }
  }, [open, onClose, stateType]);

  useEffect(() => {
    if (!open) return;
    if (stateType === "Idle" || stateType === "Error") {
      setPhase("select");
    }
  }, [open, stateType]);

  const canStart = useMemo(() => hasSelection(selection), [selection]);
  const label = useMemo(() => selectionLabel(selection), [selection]);

  const onBackOrCancel = useCallback(() => {
    if (waiting) {
      onCancel();
    } else {
      onClose();
    }
    setPhase("select");
  }, [onCancel, onClose, waiting]);

  const onStartClick = useCallback(async () => {
    if (!selection) return;
    setPhase("waiting");
    await onStart(selection);
  }, [onStart, selection]);

  return {
    stateType,
    waiting,
    selection,
    setSelection,
    canStart,
    label,
    onBackOrCancel,
    onStartClick,
  };
}
