import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { useCallback } from 'react';

import { wavRepairInPlace } from '@/shared/api';
import { useSafeInvoke } from '@/shared/hooks/useSafeInvoke';

export function useRecordingTools(appendUiError: (message: string) => void) {
    const safeInvoke = useSafeInvoke(appendUiError);

    const repairWav = useCallback(async () => {
        const selected = await openDialog({
            directory: false,
            multiple: false,
            title: 'Repair WAV header',
            filters: [{ name: 'WAV', extensions: ['wav'] }],
        });
        if (typeof selected !== 'string') return;
        await safeInvoke('wav_repair_in_place', () => wavRepairInPlace(selected));
    }, [safeInvoke]);

    return { repairWav };
}
