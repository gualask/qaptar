import { useCallback, useState } from "react";

import type { ProcessInfo } from "@/types";
import {
  windowsListActiveAudioSessionPids,
  windowsListProcesses,
} from "@/shared/api";

export function useAppCandidates() {
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [activeAudioPids, setActiveAudioPids] = useState<number[]>([]);

  const refreshProcesses = useCallback(async () => {
    setProcesses(await windowsListProcesses());
  }, []);

  const refreshActiveAudioPids = useCallback(async () => {
    setActiveAudioPids(await windowsListActiveAudioSessionPids());
  }, []);

  return {
    processes,
    activeAudioPids,
    refreshProcesses,
    refreshActiveAudioPids,
  };
}
