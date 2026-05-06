import { listen } from '@tauri-apps/api/event';
import { useEffect, useRef } from 'react';

export function useTauriEvent<TPayload>(
    eventName: string,
    onPayload: (payload: TPayload) => void,
    enabled = true,
) {
    const onPayloadRef = useRef(onPayload);
    onPayloadRef.current = onPayload;

    useEffect(() => {
        if (!enabled) return;

        let disposed = false;
        let unlisten: (() => void) | null = null;

        void (async () => {
            const off = await listen<TPayload>(eventName, (event) => {
                onPayloadRef.current(event.payload);
            });

            if (disposed) {
                off();
                return;
            }
            unlisten = off;
        })();

        return () => {
            disposed = true;
            unlisten?.();
        };
    }, [enabled, eventName]);
}
