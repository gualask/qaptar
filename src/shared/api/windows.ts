import { bridge } from '@/infra/bridge';

import type { ProcessInfo, RenderDeviceInfo } from '@/types';

export function windowsListProcesses() {
    return bridge.invoke<ProcessInfo[]>('windows_list_processes');
}

export function windowsListActiveAudioSessionPids() {
    return bridge.invoke<number[]>('windows_list_active_audio_session_pids');
}

export function windowsListRenderDevices() {
    return bridge.invoke<RenderDeviceInfo[]>('windows_list_render_devices');
}
