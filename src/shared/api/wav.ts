import { invoke } from '@tauri-apps/api/core';

export function wavRepairInPlace(path: string) {
    return invoke('wav_repair_in_place', { path });
}
