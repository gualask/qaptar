import { useCallback, useEffect, useMemo, useState } from 'react';

import type { AppSelector, RecordingState } from '@/types';
import { isValidSelector, selectorLabel } from './selector';

type Phase = 'select' | 'waiting';

export function useAppSelectModal(props: {
    open: boolean;
    recordingState: RecordingState | null;
    initialSelection?: AppSelector | null;
    onClose: () => void;
    onStart: (selection: AppSelector) => Promise<void>;
    onCancel: () => void;
}) {
    const { open, recordingState, initialSelection, onCancel, onClose, onStart } = props;

    const [phase, setPhase] = useState<Phase>('select');
    const [selection, setSelection] = useState<AppSelector | null>(initialSelection ?? null);

    const stateType = recordingState?.type ?? null;
    const waiting = phase === 'waiting';

    useEffect(() => {
        if (!open) return;
        if (stateType === 'Recording') {
            setPhase('select');
            onClose();
        }
    }, [open, onClose, stateType]);

    useEffect(() => {
        if (!open) return;
        if (stateType === 'Idle' || stateType === 'Error') {
            setPhase('select');
        }
    }, [open, stateType]);

    const canStart = useMemo(() => isValidSelector(selection), [selection]);
    const label = useMemo(() => selectorLabel(selection), [selection]);

    const onBackOrCancel = useCallback(() => {
        if (waiting) {
            onCancel();
        } else {
            onClose();
        }
        setPhase('select');
    }, [onCancel, onClose, waiting]);

    const onStartClick = useCallback(async () => {
        if (!selection) return;
        setPhase('waiting');
        await onStart(selection);
    }, [onStart, selection]);

    return {
        stateType,
        waiting,
        selection,
        setSelection,
        canStart,
        label,
        onBackOrCancel,
        onStartClick,
    };
}
