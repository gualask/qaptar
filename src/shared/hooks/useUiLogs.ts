import { useCallback, useState } from "react";

import type { LogEntry } from "@/types";

export function useUiLogs() {
  const [uiLogs, setUiLogs] = useState<LogEntry[]>([]);

  const appendUiLog = useCallback((entry: LogEntry) => {
    setUiLogs((prev) => [...prev, entry]);
  }, []);

  const appendUiWarn = useCallback(
    (message: string) => {
      appendUiLog({ ts_ms: Date.now(), level: "warn", message, path: null });
    },
    [appendUiLog],
  );

  const appendUiError = useCallback((message: string) => {
    appendUiLog({ ts_ms: Date.now(), level: "error", message, path: null });
  }, [appendUiLog]);

  const clearUiLogs = useCallback(() => setUiLogs([]), []);

  return { uiLogs, appendUiLog, appendUiWarn, appendUiError, clearUiLogs };
}
