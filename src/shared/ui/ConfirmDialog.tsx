import { IconAlertTriangle } from '@tabler/icons-react';
import type { ReactNode } from 'react';

import { useEscapeToClose } from '@/shared/hooks/useEscapeToClose';
import { Button } from '@/shared/ui/Button';
import { IconTile } from '@/shared/ui/IconTile';
import { Panel } from '@/shared/ui/Panel';
import type { Tone } from '@/shared/ui/tone';

type ConfirmTone = Extract<Tone, 'warning' | 'danger' | 'neutral'>;

const CONFIRM_BUTTON_VARIANT: Record<ConfirmTone, 'primary' | 'danger'> = {
    danger: 'danger',
    warning: 'primary',
    neutral: 'primary',
};

export function ConfirmDialog(props: {
    open: boolean;
    title: string;
    description: ReactNode;
    details?: ReactNode;
    icon?: ReactNode;
    tone?: ConfirmTone;
    cancelLabel: string;
    confirmLabel: string;
    confirmPendingLabel?: string;
    pending?: boolean;
    disableCancelWhenPending?: boolean;
    confirmDisabled?: boolean;
    cancelDisabled?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
}) {
    const tone = props.tone ?? 'warning';
    const confirmVariant = CONFIRM_BUTTON_VARIANT[tone];
    const pending = props.pending ?? false;
    const disableCancelWhenPending = props.disableCancelWhenPending ?? false;

    const isConfirmDisabled = pending || Boolean(props.confirmDisabled);
    const isCancelDisabled = Boolean(props.cancelDisabled) || (disableCancelWhenPending && pending);

    useEscapeToClose(props.open && !isCancelDisabled, props.onCancel);

    if (!props.open) return null;

    return (
        <div className="absolute inset-0 z-50 flex items-center justify-center p-6 bg-black/60">
            <Panel className="w-full max-w-md p-5">
                <div className="flex items-start gap-3">
                    <IconTile tone={tone} className="mt-0.5">
                        {props.icon ?? <IconAlertTriangle className="h-5 w-5" />}
                    </IconTile>
                    <div className="min-w-0">
                        <div className="text-base font-bold text-slate-100">{props.title}</div>
                        <div className="mt-1 text-sm text-slate-400">{props.description}</div>
                    </div>
                </div>

                {props.details ? (
                    <div className="mt-4 rounded-xl border border-slate-800 bg-slate-950/40 px-3 py-2 text-xs text-slate-300">
                        {props.details}
                    </div>
                ) : null}

                <div className="mt-5 flex items-center justify-end gap-2">
                    <Button
                        type="button"
                        variant="secondary"
                        onClick={props.onCancel}
                        disabled={isCancelDisabled}
                    >
                        {props.cancelLabel}
                    </Button>
                    <Button
                        type="button"
                        variant={confirmVariant}
                        onClick={props.onConfirm}
                        disabled={isConfirmDisabled}
                    >
                        {pending
                            ? (props.confirmPendingLabel ?? props.confirmLabel)
                            : props.confirmLabel}
                    </Button>
                </div>
            </Panel>
        </div>
    );
}
