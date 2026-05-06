import { IconAlertTriangle } from '@tabler/icons-react';
import type { ReactNode } from 'react';

import { Button } from '@/shared/ui/Button';
import { Panel } from '@/shared/ui/Panel';

type ConfirmDialogTone = 'warning' | 'danger' | 'neutral';

function iconToneClass(tone: ConfirmDialogTone) {
    if (tone === 'danger') {
        return 'bg-rose-500/20 text-rose-200';
    }
    if (tone === 'neutral') {
        return 'bg-slate-500/20 text-slate-200';
    }
    return 'bg-amber-500/20 text-amber-200';
}

export function ConfirmDialog(props: {
    open: boolean;
    title: string;
    description: ReactNode;
    details?: ReactNode;
    icon?: ReactNode;
    tone?: ConfirmDialogTone;
    cancelLabel: string;
    confirmLabel: string;
    confirmPendingLabel?: string;
    confirmVariant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    pending?: boolean;
    disableCancelWhenPending?: boolean;
    confirmDisabled?: boolean;
    cancelDisabled?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
}) {
    if (!props.open) return null;

    const tone = props.tone ?? 'warning';
    const confirmVariant = props.confirmVariant ?? 'danger';
    const pending = props.pending ?? false;
    const disableCancelWhenPending = props.disableCancelWhenPending ?? false;

    const isConfirmDisabled = pending || Boolean(props.confirmDisabled);
    const isCancelDisabled = Boolean(props.cancelDisabled) || (disableCancelWhenPending && pending);

    return (
        <div className="absolute inset-0 z-50 flex items-center justify-center p-6 bg-black/60">
            <Panel variant="solid" className="w-full max-w-md p-5">
                <div className="flex items-start gap-3">
                    <div
                        className={[
                            'mt-0.5 h-9 w-9 rounded-xl flex items-center justify-center',
                            iconToneClass(tone),
                        ].join(' ')}
                    >
                        {props.icon ?? <IconAlertTriangle className="h-5 w-5" />}
                    </div>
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
