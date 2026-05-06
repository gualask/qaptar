import { useMemo, useState } from 'react';

type ConfirmState =
    | { kind: 'none' }
    | { kind: 'delete-run'; runStatePath: string }
    | { kind: 'overwrite-run'; runStatePath: string };

export function useTranscriptionRunConfirmDialog(props: {
    onDeleteRun: (runStatePath: string) => Promise<void> | void;
    onStart: () => Promise<void> | void;
}) {
    const [confirmState, setConfirmState] = useState<ConfirmState>({ kind: 'none' });
    const [confirmPending, setConfirmPending] = useState(false);

    const closeConfirmDialog = () => setConfirmState({ kind: 'none' });

    const requestDeleteRun = (runStatePath: string) => {
        setConfirmState({ kind: 'delete-run', runStatePath });
    };

    const requestOverwriteRun = (runStatePath: string) => {
        setConfirmState({ kind: 'overwrite-run', runStatePath });
    };

    const onConfirmDialog = async () => {
        if (confirmPending) return;
        setConfirmPending(true);
        try {
            if (confirmState.kind === 'delete-run') {
                await props.onDeleteRun(confirmState.runStatePath);
            }
            if (confirmState.kind === 'overwrite-run') {
                await props.onDeleteRun(confirmState.runStatePath);
                await props.onStart();
            }
            closeConfirmDialog();
        } finally {
            setConfirmPending(false);
        }
    };

    const dialog = useMemo(() => {
        const title =
            confirmState.kind === 'overwrite-run'
                ? 'Restart selected run?'
                : 'Delete selected run?';
        const description =
            confirmState.kind === 'overwrite-run'
                ? 'This run has no pending chunks. Overwrite will delete current outputs and start again with current sidebar settings.'
                : 'This deletes the selected run state JSON and final transcript file, if present.';
        const confirmLabel =
            confirmState.kind === 'overwrite-run' ? 'Overwrite and start' : 'Delete run';
        return { title, description, confirmLabel };
    }, [confirmState.kind]);

    return {
        confirmState,
        confirmPending,
        dialog,
        closeConfirmDialog,
        onConfirmDialog,
        requestDeleteRun,
        requestOverwriteRun,
    };
}
