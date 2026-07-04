import { useEffect } from 'react';

import { usePersistedSettings } from './persistedSettings/usePersistedSettings';

export function useSettings(
    appendUiError: (message: string) => void,
    opts: { isWindows: boolean },
) {
    const persisted = usePersistedSettings(appendUiError);

    useEffect(() => {
        if (opts.isWindows) return;
        if (persisted.captureMode.type !== 'App') return;
        void persisted.setPersistedCaptureMode({ type: 'SystemMix' });
    }, [opts.isWindows, persisted.captureMode.type, persisted]);

    useEffect(() => {
        if (opts.isWindows) return;
        if (persisted.micMode !== 'auto') return;
        void persisted.setPersistedMicMode('on');
    }, [opts.isWindows, persisted.micMode, persisted]);

    return persisted;
}
