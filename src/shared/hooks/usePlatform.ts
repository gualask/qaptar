import { useEffect, useState } from 'react';

import { appGetPlatform } from '@/shared/api';
import { useSafeInvoke } from './useSafeInvoke';

export function usePlatform(appendUiError: (message: string) => void) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const [isWindows, setIsWindows] = useState(false);

    useEffect(() => {
        void (async () => {
            const platform = await safeInvoke('app_get_platform', appGetPlatform);
            setIsWindows(platform === 'windows');
        })();
    }, [safeInvoke]);

    return { isWindows };
}
