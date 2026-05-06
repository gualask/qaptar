import { useMemo } from 'react';
import { ConfirmDialog } from '@/shared/ui/ConfirmDialog';

export function QuitConfirmModal(props: {
    open: boolean;
    busy: {
        recording: boolean;
        transcription: boolean;
    };
    quitting: boolean;
    onCancelAndQuit: () => void;
    onKeepRunning: () => void;
}) {
    const busyLines = useMemo(() => {
        const out: string[] = [];
        if (props.busy.recording)
            out.push('Recording is in progress — qaptar will finalize the WAV before quitting.');
        if (props.busy.transcription)
            out.push('Transcription is running — you can resume later from the saved run.');
        return out;
    }, [props.busy.recording, props.busy.transcription]);

    return (
        <ConfirmDialog
            open={props.open}
            title="Quit qaptar?"
            description={
                props.quitting
                    ? 'Cancelling… qaptar will quit when it’s safe.'
                    : 'qaptar is busy. You can cancel the current operation and quit, or keep it running in the tray.'
            }
            details={
                busyLines.length > 0 ? (
                    <div className="space-y-1">
                        {busyLines.map((line) => (
                            <div key={line}>• {line}</div>
                        ))}
                    </div>
                ) : undefined
            }
            cancelLabel="Keep running"
            confirmLabel="Cancel & quit"
            confirmPendingLabel="Cancelling…"
            confirmVariant="danger"
            pending={props.quitting}
            onConfirm={props.onCancelAndQuit}
            onCancel={props.onKeepRunning}
        />
    );
}
