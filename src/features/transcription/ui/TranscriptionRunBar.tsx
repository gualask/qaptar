import { IconFileText, IconFolderPlus, IconRefresh, IconTrash } from '@tabler/icons-react';
import { cx } from '@/shared/cx';
import { Button } from '@/shared/ui/Button';
import { DropdownSelect } from '@/shared/ui/DropdownSelect';

const NONE_RUN_ID = '__none__';

export type TranscriptionRunOption = {
    id: string;
    label: string;
    sublabel?: string;
};

export type RunStatusTone = 'idle' | 'running' | 'done' | 'error';

function statusToneClass(tone: RunStatusTone) {
    if (tone === 'running') return 'bg-emerald-400';
    if (tone === 'done') return 'bg-cyan-400';
    if (tone === 'error') return 'bg-rose-400';
    return 'bg-slate-500';
}

export function TranscriptionRunBar(props: {
    isRunning: boolean;
    runStatePath: string | null;
    runOptions: TranscriptionRunOption[];
    canOpenRunTranscript: boolean;
    statusLabel: string;
    statusTone: RunStatusTone;
    totalChunks: number;
    doneChunks: number;
    pendingChunks: number;
    errorChunks: number;
    progressPercent: number;
    onClearSelectedRun: () => void;
    onSelectRun: (runStatePath: string) => void;
    onRefreshRuns: () => void;
    onChooseRunState: () => void;
    onOpenRunTranscript: () => void;
    onRequestDeleteRun: (runStatePath: string) => void;
}) {
    const selectedRunPath = (props.runStatePath ?? '').trim();
    const hasSelectedRun = selectedRunPath.length > 0;
    const hasProgress = props.totalChunks > 0;

    return (
        <>
            <div className="min-w-0 w-full">
                <div className="text-[10px] font-black uppercase tracking-[0.12em] text-slate-600">
                    Transcription history
                </div>
                <div className="mt-1 flex items-center gap-2 flex-wrap">
                    <div className="flex min-w-0 items-center gap-2">
                        <div className="w-72 min-w-0 shrink-0">
                            <DropdownSelect
                                placeholder="(none)"
                                disabled={props.isRunning}
                                size="sm"
                                showSelectedSublabel={false}
                                searchable={false}
                                items={[
                                    {
                                        id: NONE_RUN_ID,
                                        label: '(none)',
                                        sublabel: 'No run selected',
                                    },
                                    ...props.runOptions,
                                ]}
                                valueId={selectedRunPath || NONE_RUN_ID}
                                title={selectedRunPath || undefined}
                                onChange={(nextId) => {
                                    if (nextId === NONE_RUN_ID) {
                                        props.onClearSelectedRun();
                                        return;
                                    }
                                    props.onSelectRun(nextId);
                                }}
                                onOpen={props.onRefreshRuns}
                            />
                        </div>
                        <Button
                            type="button"
                            size="sm"
                            variant="ghost"
                            onClick={props.onRefreshRuns}
                            title="Refresh history"
                            aria-label="Refresh history"
                        >
                            <IconRefresh className="h-3.5 w-3.5" />
                        </Button>
                        <Button
                            type="button"
                            size="sm"
                            variant="ghost"
                            onClick={props.onChooseRunState}
                            disabled={props.isRunning}
                            title="Import run state (.json)"
                            aria-label="Import run state"
                        >
                            <IconFolderPlus className="h-3.5 w-3.5" />
                        </Button>
                        <Button
                            type="button"
                            size="sm"
                            variant="danger"
                            disabled={props.isRunning || !hasSelectedRun}
                            onClick={() => props.onRequestDeleteRun(selectedRunPath)}
                            title="Delete selected run"
                            aria-label="Delete selected run"
                        >
                            <IconTrash className="h-3.5 w-3.5" />
                        </Button>
                    </div>

                    <div className="ml-auto flex shrink-0 items-center gap-2">
                        <div className="h-6 w-px bg-slate-800" />
                        <Button
                            type="button"
                            size="sm"
                            variant="ghost"
                            onClick={props.onOpenRunTranscript}
                            disabled={!props.canOpenRunTranscript}
                            title="Open selected run final transcript (.txt)"
                        >
                            <IconFileText className="h-3.5 w-3.5" />
                            Open transcript
                        </Button>
                    </div>
                </div>
            </div>

            <div className="mt-3 space-y-2">
                <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 text-xs text-slate-300">
                        <span
                            className={cx(
                                'inline-block h-2 w-2 rounded-full',
                                statusToneClass(props.statusTone),
                            )}
                        />
                        <span>{props.statusLabel}</span>
                    </div>
                    {hasProgress ? (
                        <div className="text-[10px] font-mono tabular-nums text-slate-500">
                            {props.doneChunks}/{props.totalChunks} done · {props.pendingChunks}{' '}
                            pending · {props.errorChunks} error
                        </div>
                    ) : (
                        <div className="text-[10px] text-slate-500">No chunk data yet</div>
                    )}
                </div>
                <div className="h-1.5 rounded-full bg-slate-800 overflow-hidden">
                    <div
                        className="h-full bg-emerald-500 transition-[width,opacity]"
                        style={{
                            width: `${hasProgress ? Math.max(0, Math.min(100, props.progressPercent)) : 0}%`,
                            opacity: hasProgress ? 1 : 0,
                        }}
                    />
                </div>
            </div>
        </>
    );
}
