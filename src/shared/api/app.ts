import { invoke } from '@tauri-apps/api/core';

export function appGetPlatform() {
    return invoke<string>('app_get_platform');
}

export function appResolveOutputDir(outDir: string | null) {
    return invoke<string>('app_resolve_output_dir', { outDir });
}

export function appQuit() {
    return invoke<void>('app_quit');
}

export const APP_EVENTS = {
    quitRequested: 'qaptar://app-quit-requested',
} as const;
