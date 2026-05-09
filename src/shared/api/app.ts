import { bridge } from '@/infra/bridge';

export function appGetPlatform() {
    return bridge.invoke<string>('app_get_platform');
}

export function appResolveOutputDir(outDir: string | null) {
    return bridge.invoke<string>('app_resolve_output_dir', { outDir });
}

export function appQuit() {
    return bridge.invoke<void>('app_quit');
}

export const APP_EVENTS = {
    quitRequested: 'qaptar://app-quit-requested',
} as const;
