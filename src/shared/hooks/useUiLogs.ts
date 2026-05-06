import { useCallback, useState } from 'react';

import type { LogEntry } from '@/types';

export type UiLogScope = 'app' | 'recording' | 'transcription';

type ScopedLogEntry = {
    scope: UiLogScope;
    entry: LogEntry;
};

export function useUiLogs() {
    const [uiLogs, setUiLogs] = useState<ScopedLogEntry[]>([]);

    const appendUiLog = useCallback((entry: LogEntry, scope: UiLogScope = 'app') => {
        setUiLogs((prev) => [...prev, { scope, entry }]);
    }, []);

    const appendUiWarn = useCallback(
        (message: string, scope: UiLogScope = 'app') => {
            appendUiLog({ ts_ms: Date.now(), level: 'warn', message, path: null }, scope);
        },
        [appendUiLog],
    );

    const appendUiError = useCallback(
        (message: string, scope: UiLogScope = 'app') => {
            appendUiLog({ ts_ms: Date.now(), level: 'error', message, path: null }, scope);
        },
        [appendUiLog],
    );

    const clearUiLogs = useCallback((scope?: UiLogScope) => {
        setUiLogs((prev) => (scope ? prev.filter((item) => item.scope !== scope) : []));
    }, []);

    const getUiLogs = useCallback(
        (scope?: UiLogScope) =>
            (scope ? uiLogs.filter((item) => item.scope === scope) : uiLogs).map(
                (item) => item.entry,
            ),
        [uiLogs],
    );

    return {
        getUiLogs,
        appendUiWarn,
        appendUiError,
        clearUiLogs,
    };
}
