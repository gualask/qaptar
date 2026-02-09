import { useCallback, useEffect, useState } from "react";

import type { AudioProfileId, CaptureMode, MicModeId, RecordingState } from "@/types";
import { recordingGetState, recordingStart, recordingStop } from "@/shared/api";
import { useSafeInvoke } from "@/shared/hooks/useSafeInvoke";
import { useTauriEvent } from "@/shared/hooks/useTauriEvent";
import { filestampLocal } from "@/shared/filestamp";

export function useRecordingState(appendUiError: (message: string) => void) {
  const safeInvoke = useSafeInvoke(appendUiError);
  const [recordingState, setRecordingState] = useState<RecordingState | null>(null);

  const refreshState = useCallback(async () => {
    const state = await safeInvoke("recording_get_state", recordingGetState);
    if (state) setRecordingState(state);
  }, [safeInvoke]);

  useTauriEvent<RecordingState>("qaptar://recording-state", setRecordingState);

  useEffect(() => {
    void refreshState();
  }, [refreshState]);

  const start = useCallback(
    async (args: {
      profile: AudioProfileId;
      mode: CaptureMode;
      micMode: MicModeId;
      outDir: string | null;
      renderDeviceId: string | null;
    }) => {
      await safeInvoke("recording_start", () =>
        recordingStart({ ...args, filestamp: filestampLocal() }),
      );
    },
    [safeInvoke],
  );

  const stop = useCallback(async () => {
    await safeInvoke("recording_stop", recordingStop);
  }, [safeInvoke]);

  return { recordingState, refreshState, start, stop };
}
