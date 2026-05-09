import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as tauriOpenDialog } from '@tauri-apps/plugin-dialog';
import { openPath as tauriOpenPath } from '@tauri-apps/plugin-opener';

import type { OpenDialogOptions, OpenDialogResult, TauriBridge, Unlisten } from './types';

export const tauriBridgeReal: TauriBridge = {
    invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
        return tauriInvoke<T>(cmd, args);
    },

    async listen<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
        return tauriListen<T>(event, (e) => handler(e.payload));
    },

    openDialog(options: OpenDialogOptions): Promise<OpenDialogResult> {
        return tauriOpenDialog(options) as Promise<OpenDialogResult>;
    },

    openPath(path: string): Promise<void> {
        return tauriOpenPath(path);
    },

    async windowHide(): Promise<void> {
        await getCurrentWindow().hide();
    },

    windowIsVisible(): Promise<boolean> {
        return getCurrentWindow().isVisible();
    },

    windowIsMinimized(): Promise<boolean> {
        return getCurrentWindow().isMinimized();
    },

    windowOnFocusChanged(handler: (focused: boolean) => void): Promise<Unlisten> {
        return getCurrentWindow().onFocusChanged((event) => handler(event.payload));
    },

    windowOnResized(handler: () => void): Promise<Unlisten> {
        return getCurrentWindow().onResized(() => handler());
    },
};
