import { selectorKeyFromProcess } from '@/features/appSelection/model/selector';
import type { ProcessInfo } from '@/types';

export type AppEntry = {
    key: string;
    display: string;
    exe_path: string | null;
    name: string;
    pids: number[];
};

export function buildAppEntries(list: ProcessInfo[]): AppEntry[] {
    const map = new Map<string, AppEntry>();
    for (const p of list) {
        const key = selectorKeyFromProcess(p);
        const exePath = p.exe_path ?? null;
        const name = p.name;
        const display = exePath ? basename(exePath) : name;

        const existing = map.get(key);
        if (existing) {
            existing.pids.push(p.pid);
        } else {
            map.set(key, { key, display, exe_path: exePath, name, pids: [p.pid] });
        }
    }

    const entries = Array.from(map.values());
    for (const e of entries) e.pids.sort((a, b) => a - b);
    entries.sort((a, b) => a.display.toLowerCase().localeCompare(b.display.toLowerCase()));
    return entries;
}

export function basename(p: string): string {
    const normalized = p.split('\\').join('/');
    const parts = normalized.split('/').filter(Boolean);
    return parts.length ? parts[parts.length - 1] : p;
}

export function formatAppMain(a: AppEntry, activeSet: ReadonlySet<number>): string {
    const activeCount = a.pids.filter((pid) => activeSet.has(pid)).length;
    const meta = a.pids.length
        ? ` (${a.pids.length} procs${activeCount ? `, ${activeCount} active` : ''})`
        : '';
    return `${a.display}${meta}`;
}
