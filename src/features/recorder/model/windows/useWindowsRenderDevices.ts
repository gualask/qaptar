import { useCallback, useEffect, useState } from 'react';
import { windowsListRenderDevices } from '@/shared/api';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import type { RenderDeviceInfo } from '@/types';

export function useWindowsRenderDevices(
    appendUiError: (message: string) => void,
    opts: { enabled: boolean },
) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const [devices, setDevices] = useState<RenderDeviceInfo[]>([]);

    const refresh = useCallback(async () => {
        const list = await safeInvoke('windows_list_render_devices', windowsListRenderDevices);
        if (!list) return;
        setDevices(list);
    }, [safeInvoke]);

    useEffect(() => {
        if (!opts.enabled) return;
        void refresh();
    }, [opts.enabled, refresh]);

    return { devices, refresh };
}
