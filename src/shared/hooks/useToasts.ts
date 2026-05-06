import { useCallback, useRef, useState } from 'react';

export type ToastLevel = 'info' | 'warn' | 'error';

export type Toast = {
    id: number;
    level: ToastLevel;
    message: string;
};

export function useToasts(opts?: { durationMs?: number }) {
    const durationMs = opts?.durationMs ?? 4500;
    const [toasts, setToasts] = useState<Toast[]>([]);
    const nextId = useRef(1);

    const dismissToast = useCallback((id: number) => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
    }, []);

    const pushToast = useCallback(
        (level: ToastLevel, message: string) => {
            const id = nextId.current++;
            setToasts((prev) => [...prev, { id, level, message }]);
            window.setTimeout(() => dismissToast(id), durationMs);
        },
        [dismissToast, durationMs],
    );

    return { toasts, pushToast, dismissToast };
}
