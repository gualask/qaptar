import { useCallback } from 'react';

export function useSafeInvoke(appendUiError: (message: string) => void) {
    return useCallback(
        async function safeInvoke<T>(label: string, fn: () => Promise<T>): Promise<T | null> {
            try {
                return await fn();
            } catch (e) {
                appendUiError(`${label} failed: ${String(e)}`);
                return null;
            }
        },
        [appendUiError],
    );
}
