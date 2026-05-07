import { useCallback, useEffect, useMemo, useReducer } from 'react';

import type { AppSelector, RecordingState } from '@/types';
import { isValidSelector, selectorLabel } from './selector';

type Phase = 'select' | 'waiting' | 'error';

type State = {
    phase: Phase;
    selection: AppSelector | null;
};

type Action =
    | { type: 'reset' }
    | { type: 'setSelection'; payload: AppSelector | null }
    | { type: 'startRequested' }
    | { type: 'errorReceived' };

function reducer(state: State, action: Action): State {
    switch (action.type) {
        case 'reset':
            return state.phase === 'select' ? state : { ...state, phase: 'select' };
        case 'setSelection':
            return { ...state, selection: action.payload };
        case 'startRequested':
            return { ...state, phase: 'waiting' };
        case 'errorReceived':
            return state.phase === 'waiting' ? { ...state, phase: 'error' } : state;
    }
}

export function useAppSelectModal(props: {
    open: boolean;
    recordingState: RecordingState | null;
    initialSelection?: AppSelector | null;
    onClose: () => void;
    onStart: (selection: AppSelector) => Promise<void>;
    onCancel: () => void;
}) {
    const { open, recordingState, initialSelection, onCancel, onClose, onStart } = props;

    const [{ phase, selection }, dispatch] = useReducer(
        reducer,
        undefined,
        (): State => ({ phase: 'select', selection: initialSelection ?? null }),
    );

    const stateType = recordingState?.type ?? null;
    const waiting = phase === 'waiting';
    const isError = phase === 'error';

    useEffect(() => {
        if (open) dispatch({ type: 'reset' });
    }, [open]);

    useEffect(() => {
        if (!open) return;
        if (stateType === 'Recording') {
            onClose();
            return;
        }
        if (stateType === 'Error') {
            dispatch({ type: 'errorReceived' });
            return;
        }
        if (stateType === 'Idle') {
            dispatch({ type: 'reset' });
        }
    }, [open, onClose, stateType]);

    const errorMessage = useMemo(() => {
        if (!isError) return null;
        return recordingState?.type === 'Error' ? recordingState.message : null;
    }, [isError, recordingState]);

    const canStart = useMemo(() => isValidSelector(selection), [selection]);
    const label = useMemo(() => selectorLabel(selection), [selection]);

    const setSelection = useCallback((next: AppSelector | null) => {
        dispatch({ type: 'setSelection', payload: next });
    }, []);

    const onBackOrCancel = useCallback(() => {
        if (waiting) {
            onCancel();
        } else {
            onClose();
        }
        dispatch({ type: 'reset' });
    }, [onCancel, onClose, waiting]);

    const onStartClick = useCallback(async () => {
        if (!selection) return;
        dispatch({ type: 'startRequested' });
        await onStart(selection);
    }, [onStart, selection]);

    return {
        stateType,
        phase,
        waiting,
        isError,
        errorMessage,
        selection,
        setSelection,
        canStart,
        label,
        onBackOrCancel,
        onStartClick,
    };
}
