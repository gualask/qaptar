import { useCallback, useEffect, useState } from 'react';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';
import type { LogEntry } from '@/types';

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
        if (next !== null) setBackendLogs(next);
    }, [opts.eventName, opts.getLogs, safeInvoke]);

    const clearLogs = useCallback(async () => {
        if (!opts.clearLogs) return;
        const cleared = await safeInvoke(`${opts.eventName}.clear_logs`, opts.clearLogs);
        if (cleared === null) return;
        setBackendLogs([]);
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
