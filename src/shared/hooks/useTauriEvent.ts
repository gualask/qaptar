import { useEffect, useRef } from 'react';

import { bridge } from '@/infra/bridge';

export function useTauriEvent<TPayload>(
    eventName: string,
    onPayload: (payload: TPayload) => void,
    enabled = true,
    onReady?: () => void,
) {
    const onPayloadRef = useRef(onPayload);
    onPayloadRef.current = onPayload;
    const onReadyRef = useRef(onReady);
    onReadyRef.current = onReady;

    useEffect(() => {
        if (!enabled) return;

        let disposed = false;
        let unlisten: (() => void) | null = null;

        void (async () => {
            const off = await bridge.listen<TPayload>(eventName, (payload) => {
                onPayloadRef.current(payload);
            });

            if (disposed) {
                off();
                return;
            }
            unlisten = off;
            onReadyRef.current?.();
        })();

        return () => {
            disposed = true;
            unlisten?.();
        };
    }, [enabled, eventName]);
}
