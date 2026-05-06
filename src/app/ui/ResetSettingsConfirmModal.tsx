import { ConfirmDialog } from '@/shared/ui/ConfirmDialog';

export function ResetSettingsConfirmModal(props: {
    open: boolean;
    resetting: boolean;
    onConfirm: () => void;
    onCancel: () => void;
}) {
    return (
        <ConfirmDialog
            open={props.open}
            title="Reset settings to defaults?"
            description="This resets recorder and transcription settings in config.json. This action cannot be undone."
            details="Output directory, capture mode, gains, device selection, and transcription defaults will be restored."
            cancelLabel="Keep settings"
            confirmLabel="Reset now"
            confirmPendingLabel="Resetting…"
            confirmVariant="danger"
            pending={props.resetting}
            disableCancelWhenPending
            onConfirm={props.onConfirm}
            onCancel={props.onCancel}
        />
    );
}
