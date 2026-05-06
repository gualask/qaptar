import { useCallback, useState } from 'react';

import type { ToastLevel } from '@/shared/hooks/useToasts';

export function useResetSettingsFlow(params: {
    appBusy: boolean;
    resetPersistedSettings: () => Promise<boolean>;
    pushToast: (level: ToastLevel, message: string) => void;
}) {
    const { appBusy, resetPersistedSettings, pushToast } = params;
    const [resetSettingsOpen, setResetSettingsOpen] = useState(false);
    const [resetSettingsPending, setResetSettingsPending] = useState(false);

    const requestResetSettings = useCallback(() => {
        if (appBusy) {
            pushToast('warn', 'Stop recording/transcription before resetting settings.');
            return;
        }
        setResetSettingsOpen(true);
    }, [appBusy, pushToast]);

    const confirmResetSettings = useCallback(async () => {
        if (appBusy || resetSettingsPending) return;
        setResetSettingsPending(true);
        const ok = await resetPersistedSettings();
        setResetSettingsPending(false);
        if (!ok) return;
        setResetSettingsOpen(false);
        pushToast('info', 'Settings reset to defaults.');
    }, [appBusy, pushToast, resetPersistedSettings, resetSettingsPending]);

    const closeResetSettings = useCallback(() => {
        if (resetSettingsPending) return;
        setResetSettingsOpen(false);
    }, [resetSettingsPending]);

    return {
        requestResetSettings,
        resetSettingsDialog: {
            open: resetSettingsOpen,
            resetting: resetSettingsPending,
            actions: {
                confirm: confirmResetSettings,
                close: closeResetSettings,
            },
        },
    };
}
