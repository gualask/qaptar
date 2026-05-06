import { invoke } from '@tauri-apps/api/core';

import type { ProcessInfo, RenderDeviceInfo } from '@/types';

export function windowsListProcesses() {
    return invoke<ProcessInfo[]>('windows_list_processes');
}

export function windowsListActiveAudioSessionPids() {
    return invoke<number[]>('windows_list_active_audio_session_pids');
}

export function windowsListRenderDevices() {
    return invoke<RenderDeviceInfo[]>('windows_list_render_devices');
}
