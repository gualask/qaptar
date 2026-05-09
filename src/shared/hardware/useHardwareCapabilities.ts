import { useEffect, useRef, useState } from 'react';

import { type HardwareCapabilities, systemGetHardwareCapabilities } from '@/shared/api/system';

let cachedPromise: Promise<HardwareCapabilities> | null = null;

function getCapabilitiesOnce(): Promise<HardwareCapabilities> {
    if (cachedPromise) return cachedPromise;
    cachedPromise = systemGetHardwareCapabilities().catch((e) => {
        cachedPromise = null;
        throw e;
    });
    return cachedPromise;
}

export function useHardwareCapabilities(args?: {
    enabled?: boolean;
    onError?: (message: string) => void;
}): HardwareCapabilities | null {
    const enabled = args?.enabled ?? true;
    const [caps, setCaps] = useState<HardwareCapabilities | null>(null);

    const onErrorRef = useRef(args?.onError);
    onErrorRef.current = args?.onError;

    useEffect(() => {
        if (!enabled) return;
        let cancelled = false;
        getCapabilitiesOnce()
            .then((c) => {
                if (!cancelled) setCaps(c);
            })
            .catch((e) => {
                onErrorRef.current?.(`Hardware capabilities fetch failed: ${String(e)}`);
            });
        return () => {
            cancelled = true;
        };
    }, [enabled]);

    return caps;
}
