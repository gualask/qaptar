import { useEffect, useState } from 'react';

import { bridge } from '@/infra/bridge';

async function computeUiActive() {
    const visible = await bridge.windowIsVisible().catch(() => true);
    const minimized = await bridge.windowIsMinimized().catch(() => false);
    const docVisible = document.visibilityState !== 'hidden';
    return visible && !minimized && docVisible;
}

export function useUiActive(args: { pollWhileRecording: boolean }) {
    const [uiActive, setUiActive] = useState(true);

    useEffect(() => {
        let disposed = false;

        async function refresh() {
            const next = await computeUiActive();
            if (!disposed) setUiActive(next);
        }

        void refresh();

        const unlistenAll: Array<() => void> = [];
        void (async () => {
            const off = await bridge.windowOnFocusChanged(() => {
                void refresh();
            });
            if (disposed) {
                off();
                return;
            }
            unlistenAll.push(off);
        })();

        void (async () => {
            const off = await bridge.windowOnResized(() => {
                void refresh();
            });
            if (disposed) {
                off();
                return;
            }
            unlistenAll.push(off);
        })();

        const onVisibility = () => {
            void refresh();
        };
        document.addEventListener('visibilitychange', onVisibility);

        return () => {
            disposed = true;
            document.removeEventListener('visibilitychange', onVisibility);
            for (const off of unlistenAll) off();
        };
    }, []);

    useEffect(() => {
        if (!args.pollWhileRecording) return;
        let disposed = false;

        const id = window.setInterval(() => {
            void (async () => {
                const next = await computeUiActive();
                if (!disposed) setUiActive(next);
            })();
        }, 1000);

        return () => {
            disposed = true;
            window.clearInterval(id);
        };
    }, [args.pollWhileRecording]);

    return uiActive;
}
