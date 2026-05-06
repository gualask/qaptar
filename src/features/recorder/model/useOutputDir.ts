import { openPath } from '@tauri-apps/plugin-opener';
import { useCallback, useEffect, useState } from 'react';

import { appResolveOutputDir } from '@/shared/api';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';
import { emptyToNull } from '@/shared/strings';

export function useOutputDir(appendUiError: (message: string) => void, outputDir: string) {
    const safeInvoke = useSafeInvoke(appendUiError);
    const [effectiveOutputDir, setEffectiveOutputDir] = useState<string>('');
    const [resolveError, setResolveError] = useState<string>('');

    const resolve = useCallback(async () => {
        try {
            const resolved = await appResolveOutputDir(emptyToNull(outputDir));
            setEffectiveOutputDir(resolved);
            setResolveError('');
        } catch (e) {
            setEffectiveOutputDir('');
            setResolveError(String(e));
        }
    }, [outputDir]);

    useEffect(() => {
        void resolve();
    }, [resolve]);

    const openResolvedDir = useCallback(async () => {
        const resolved = await safeInvoke('app_resolve_output_dir', () =>
            appResolveOutputDir(emptyToNull(outputDir)),
        );
        if (!resolved) return;
        await safeInvoke('opener.open_path', () => openPath(resolved));
    }, [outputDir, safeInvoke]);

    return { effectiveOutputDir, resolveError, resolve, openResolvedDir };
}
