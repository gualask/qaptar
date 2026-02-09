import { useCallback, useEffect, useState } from "react";

import type { LogEntry } from "@/types";
import { useSafeInvoke } from "@/shared/hooks/useSafeInvoke";
import { useTauriEvent } from "@/shared/hooks/useTauriEvent";

export function useBackendLogs(
  appendUiError: (message: string) => void,
  opts: {
    eventName: string;
    getLogs: () => Promise<LogEntry[]>;
    clearLogs?: () => Promise<unknown>;
  },
) {
  const safeInvoke = useSafeInvoke(appendUiError);
  const [backendLogs, setBackendLogs] = useState<LogEntry[]>([]);

  const loadLogs = useCallback(async () => {
    const next = await safeInvoke(`${opts.eventName}.get_logs`, opts.getLogs);
    if (next) setBackendLogs(next);
  }, [opts.eventName, opts.getLogs, safeInvoke]);

  const clearLogs = useCallback(async () => {
    if (!opts.clearLogs) return;
    if (!(await safeInvoke(`${opts.eventName}.clear_logs`, opts.clearLogs))) return;
    await loadLogs();
  }, [loadLogs, opts.clearLogs, opts.eventName, safeInvoke]);

  useTauriEvent<LogEntry>(opts.eventName, (entry) => {
    setBackendLogs((prev) => [...prev, entry]);
  });

  useEffect(() => {
    void loadLogs();
  }, [loadLogs]);

  return { backendLogs, loadLogs, clearLogs };
}
