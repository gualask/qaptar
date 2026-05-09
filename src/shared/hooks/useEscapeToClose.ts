import { useEffect } from 'react';

export function useEscapeToClose(active: boolean, onClose: () => void): void {
    useEffect(() => {
        if (!active) return;
        const handler = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                event.stopPropagation();
                onClose();
            }
        };
        document.addEventListener('keydown', handler);
        return () => document.removeEventListener('keydown', handler);
    }, [active, onClose]);
}
