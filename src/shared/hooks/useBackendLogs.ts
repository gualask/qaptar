import { useCallback, useRef, useState } from 'react';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { useTauriEvent } from '@/shared/hooks/useTauriEvent';
import type { LogEntry } from '@/types';

export function useBackendLogs(
    appendUiError: (message: string) => void,
    opts: {
        eventName: string;
        snapshotEventName: string;
        subscribe: () => Promise<unknown>;
        clearLogs?: () => Promise<unknown>;
    },
) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const [backendLogs, setBackendLogs] = useState<LogEntry[]>([]);
    const clearedAtRef = useRef(0);

    const subscribe = useCallback(() => {
        void safeInvoke(`${opts.eventName}.subscribe`, opts.subscribe);
    }, [opts.eventName, opts.subscribe, safeInvoke]);

    const clearLogs = useCallback(async () => {
        if (!opts.clearLogs) return;
        clearedAtRef.current = Date.now();
        setBackendLogs([]);
        await safeInvoke(`${opts.eventName}.clear_logs`, opts.clearLogs);
    }, [opts.clearLogs, opts.eventName, safeInvoke]);

    useTauriEvent<LogEntry>(
        opts.eventName,
        (entry) => {
            if (entry.ts_ms < clearedAtRef.current) return;
            setBackendLogs((prev) => [...prev, entry]);
        },
        true,
        subscribe,
    );

    useTauriEvent<LogEntry[]>(opts.snapshotEventName, (snapshot) => {
        clearedAtRef.current = 0;
        setBackendLogs(snapshot);
    });

    return { backendLogs, clearLogs };
}
