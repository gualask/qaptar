import { IconBug, IconFileText, IconMicrophone, IconPower, IconRotate } from '@tabler/icons-react';
import type { ReactNode } from 'react';

import { cx } from '@/shared/cx';
import { Button } from '@/shared/ui/Button';

export type AppMode = 'record' | 'transcribe';

function modeLabel(mode: AppMode) {
    return mode === 'record' ? 'Recorder' : 'Transcription';
}

function modeIcon(mode: AppMode) {
    return mode === 'record' ? (
        <IconMicrophone className="h-5 w-5" />
    ) : (
        <IconFileText className="h-5 w-5" />
    );
}

export function AppLayout(props: {
    mode: AppMode;
    onChangeMode: (next: AppMode) => void;
    sidebarContent: ReactNode;
    mainContent: ReactNode;
    debugLogEnabled: boolean;
    onToggleDebugLog: (enabled: boolean) => void;
    onResetSettings: () => void;
    onQuit: () => void;
}) {
    return (
        <div className="flex h-full overflow-hidden">
            <aside className="w-72 shrink-0 border-r border-slate-800 bg-slate-900/30 p-5 flex flex-col gap-5">
                <div className="flex items-center gap-3">
                    <div className="h-9 w-9 rounded-xl bg-emerald-500 text-slate-950 flex items-center justify-center">
                        {modeIcon(props.mode)}
                    </div>
                    <div>
                        <div className="text-lg font-bold tracking-tight">Qaptar</div>
                        <div className="text-xs text-slate-500">{modeLabel(props.mode)}</div>
                    </div>
                </div>

                <div className="rounded-2xl border border-slate-800 bg-slate-950/40 p-1 flex gap-1">
                    <button
                        type="button"
                        onClick={() => props.onChangeMode('record')}
                        className={cx(
                            'flex-1 px-3 py-2 rounded-xl text-xs font-bold tracking-wide transition',
                            props.mode === 'record'
                                ? 'bg-emerald-500 text-slate-950'
                                : 'text-slate-300 hover:bg-white/5',
                        )}
                    >
                        Record
                    </button>
                    <button
                        type="button"
                        onClick={() => props.onChangeMode('transcribe')}
                        className={cx(
                            'flex-1 px-3 py-2 rounded-xl text-xs font-bold tracking-wide transition',
                            props.mode === 'transcribe'
                                ? 'bg-emerald-500 text-slate-950'
                                : 'text-slate-300 hover:bg-white/5',
                        )}
                    >
                        Transcribe
                    </button>
                </div>

                <div className="min-h-0 flex-1 overflow-y-auto pr-1 space-y-5">
                    {props.sidebarContent}
                </div>

                <div className="pt-4 border-t border-slate-800">
                    <Button
                        type="button"
                        size="sm"
                        variant={props.debugLogEnabled ? 'secondary' : 'ghost'}
                        onClick={() => props.onToggleDebugLog(!props.debugLogEnabled)}
                        className="w-full mb-2"
                    >
                        <IconBug className="h-3.5 w-3.5" />
                        Debug log: {props.debugLogEnabled ? 'On' : 'Off'}
                    </Button>
                    <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        onClick={props.onResetSettings}
                        className="w-full mb-2"
                    >
                        <IconRotate className="h-3.5 w-3.5" />
                        Reset settings
                    </Button>
                    <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={props.onQuit}
                        className="w-full"
                    >
                        <IconPower className="h-3.5 w-3.5" />
                        Quit
                    </Button>
                </div>
            </aside>

            <div className="flex-1 min-w-0 flex flex-col">{props.mainContent}</div>
        </div>
    );
}
