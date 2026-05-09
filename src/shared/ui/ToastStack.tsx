import { IconX } from '@tabler/icons-react';
import { cx } from '@/shared/cx';
import type { Toast } from '@/shared/hooks/useToasts';
import { Button } from './Button';

export function ToastStack(props: { toasts: Toast[]; onDismiss: (id: number) => void }) {
    if (props.toasts.length === 0) return null;

    return (
        <div className="pointer-events-none absolute bottom-4 right-4 z-50 flex w-[360px] max-w-[90vw] flex-col-reverse gap-2">
            {props.toasts.map((t) => (
                <div
                    key={t.id}
                    className={cx(
                        'pointer-events-auto rounded-2xl border bg-slate-950/70 backdrop-blur px-4 py-3 shadow-lg animate-toast-enter motion-reduce:animate-none',
                        t.level === 'error'
                            ? 'border-rose-400/30'
                            : t.level === 'warn'
                              ? 'border-amber-300/25'
                              : 'border-white/10',
                    )}
                >
                    <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                            <div
                                className={cx(
                                    'text-eyebrow-strong',
                                    t.level === 'error'
                                        ? 'text-rose-300'
                                        : t.level === 'warn'
                                          ? 'text-amber-200'
                                          : 'text-slate-300',
                                )}
                            >
                                {t.level}
                            </div>
                            <div className="mt-1 text-sm text-slate-100">{t.message}</div>
                        </div>

                        <Button
                            type="button"
                            size="icon"
                            variant="ghost"
                            onClick={() => props.onDismiss(t.id)}
                        >
                            <IconX className="h-3.5 w-3.5" />
                        </Button>
                    </div>
                </div>
            ))}
        </div>
    );
}
