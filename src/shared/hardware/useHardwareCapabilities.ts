import { useEffect, useState } from 'react';

import {
    systemGetHardwareCapabilities,
    type HardwareCapabilities,
} from '@/shared/api/system';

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

    useEffect(() => {
        if (!enabled) return;
        let cancelled = false;
        getCapabilitiesOnce()
            .then((c) => {
                if (!cancelled) setCaps(c);
            })
            .catch((e) => {
                args?.onError?.(`Hardware capabilities fetch failed: ${String(e)}`);
            });
        return () => {
            cancelled = true;
        };
    }, [enabled]);

    return caps;
}
