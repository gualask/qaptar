import { type RefObject, useEffect, useState } from 'react';

export function useResizeObserverSize(
    ref: RefObject<HTMLElement | null>,
    opts: { minW: number; minH: number },
) {
    const [size, setSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });

    useEffect(() => {
        const el = ref.current;
        if (!el) return;

        function refresh() {
            const width = el?.clientWidth ?? 0;
            const height = el?.clientHeight ?? 0;
            const nextW = Math.max(opts.minW, Math.floor(width));
            const nextH = Math.max(opts.minH, Math.floor(height));
            setSize((prev) =>
                prev.w === nextW && prev.h === nextH ? prev : { w: nextW, h: nextH },
            );
        }

        refresh();

        const RO = (globalThis as unknown as { ResizeObserver?: typeof ResizeObserver })
            .ResizeObserver;
        if (!RO) {
            const id = window.setInterval(refresh, 500);
            return () => window.clearInterval(id);
        }

        const ro = new RO(() => refresh());
        ro.observe(el);
        return () => ro.disconnect();
    }, [opts.minH, opts.minW, ref]);

    return size;
}
