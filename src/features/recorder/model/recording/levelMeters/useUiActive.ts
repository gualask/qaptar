import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useState } from 'react';

async function computeUiActive(win: ReturnType<typeof getCurrentWindow>) {
    const visible = await win.isVisible().catch(() => true);
    const minimized = await win.isMinimized().catch(() => false);
    const docVisible = document.visibilityState !== 'hidden';
    return visible && !minimized && docVisible;
}

export function useUiActive(args: { pollWhileRecording: boolean }) {
    const [uiActive, setUiActive] = useState(true);

    useEffect(() => {
        let disposed = false;
        const win = getCurrentWindow();

        async function refresh() {
            const next = await computeUiActive(win);
            if (!disposed) setUiActive(next);
        }

        void refresh();

        const unlistenAll: Array<() => void> = [];
        void (async () => {
            const off = await win.onFocusChanged(() => {
                void refresh();
            });
            if (disposed) {
                off();
                return;
            }
            unlistenAll.push(off);
        })();

        void (async () => {
            const off = await win.onResized(() => {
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
        const win = getCurrentWindow();
        let disposed = false;

        const id = window.setInterval(() => {
            void (async () => {
                const next = await computeUiActive(win);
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
