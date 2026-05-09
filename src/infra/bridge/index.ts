import { tauriBridgeReal } from './tauri-bridge-real';
import type { TauriBridge } from './types';

let activeBridge: TauriBridge = tauriBridgeReal;

export function setBridge(next: TauriBridge): void {
    activeBridge = next;
}

export function getBridge(): TauriBridge {
    return activeBridge;
}

export const bridge: TauriBridge = {
    invoke: (cmd, args) => activeBridge.invoke(cmd, args),
    listen: (event, handler) => activeBridge.listen(event, handler),
    openDialog: (options) => activeBridge.openDialog(options),
    openPath: (path) => activeBridge.openPath(path),
    windowHide: () => activeBridge.windowHide(),
    windowIsVisible: () => activeBridge.windowIsVisible(),
    windowIsMinimized: () => activeBridge.windowIsMinimized(),
    windowOnFocusChanged: (handler) => activeBridge.windowOnFocusChanged(handler),
    windowOnResized: (handler) => activeBridge.windowOnResized(handler),
};

export type { OpenDialogOptions, OpenDialogResult, TauriBridge, Unlisten } from './types';
