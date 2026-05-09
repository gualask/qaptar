import { bridge } from '@/infra/bridge';

export function wavRepairInPlace(path: string) {
    return bridge.invoke('wav_repair_in_place', { path });
}
