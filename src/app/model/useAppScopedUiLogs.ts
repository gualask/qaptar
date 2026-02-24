import { useCallback, useMemo } from "react";

import type { LogEntry } from "@/types";
import { useUiLogs, type UiLogScope } from "@/shared/hooks/useUiLogs";

const APP_LOG_PREFIX = "[APP] ";
const sortLogsByTimestamp = (a: LogEntry, b: LogEntry) => a.ts_ms - b.ts_ms;

function withAppLogPrefix(logs: LogEntry[]): LogEntry[] {
  return logs.map((entry) =>
    entry.message.startsWith(APP_LOG_PREFIX) ? entry : { ...entry, message: `${APP_LOG_PREFIX}${entry.message}` },
  );
}

export function mergeSortedLogs(...groups: LogEntry[][]): LogEntry[] {
  return groups.flat().sort(sortLogsByTimestamp);
}

export function useAppScopedUiLogs() {
  const { getUiLogs, appendUiWarn, appendUiError, clearUiLogs } = useUiLogs();

  const appendRecorderUiWarn = useCallback((message: string) => appendUiWarn(message, "recording"), [appendUiWarn]);
  const appendRecorderUiError = useCallback((message: string) => appendUiError(message, "recording"), [appendUiError]);
  const appendTranscriptionUiError = useCallback(
    (message: string) => appendUiError(message, "transcription"),
    [appendUiError],
  );

  const appUiLogs = getUiLogs("app");
  const panelAppUiLogs = useMemo(() => withAppLogPrefix(appUiLogs), [appUiLogs]);
  const getPanelUiLogs = useCallback(
    (scope: UiLogScope) => mergeSortedLogs(panelAppUiLogs, getUiLogs(scope)),
    [getUiLogs, panelAppUiLogs],
  );
  const recordingUiLogs = useMemo(() => getPanelUiLogs("recording"), [getPanelUiLogs]);
  const transcriptionUiLogs = useMemo(() => getPanelUiLogs("transcription"), [getPanelUiLogs]);

  const clearUiLogScopes = useCallback(
    (...scopes: UiLogScope[]) => scopes.forEach((scope) => clearUiLogs(scope)),
    [clearUiLogs],
  );
  const clearRecorderUiLogs = useCallback(() => clearUiLogScopes("recording", "app"), [clearUiLogScopes]);
  const clearTranscriptionUiLogs = useCallback(() => clearUiLogScopes("transcription", "app"), [clearUiLogScopes]);

  return {
    appendUiError,
    appendRecorderUiWarn,
    appendRecorderUiError,
    appendTranscriptionUiError,
    recordingUiLogs,
    transcriptionUiLogs,
    clearRecorderUiLogs,
    clearTranscriptionUiLogs,
  };
}
