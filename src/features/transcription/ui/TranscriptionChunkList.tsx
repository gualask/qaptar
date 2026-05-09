import { IconRefresh } from '@tabler/icons-react';
import { useState } from 'react';
import type { ChunkUiStatus } from '@/features/transcription/model/transcriptionTypes';
import { cx } from '@/shared/cx';
import { Badge } from '@/shared/ui/Badge';
import { Button } from '@/shared/ui/Button';
import type { Tone } from '@/shared/ui/tone';

export type TranscriptionChunkListItem = {
    index: number;
    status: ChunkUiStatus;
    text: string;
    error: string | null;
};

function statusTone(status: ChunkUiStatus): Tone {
    if (status === 'done') return 'success';
    if (status === 'error') return 'danger';
    return 'warning';
}

function previewText(chunk: TranscriptionChunkListItem, maxChars = 260) {
    const text = chunk.text.trim();
    if (!text) {
        if (chunk.status === 'pending') return { value: '…', truncated: false };
        if (chunk.status === 'done') return { value: 'Silence/noise', truncated: false };
        return { value: '(empty)', truncated: false };
    }
    if (text.length <= maxChars) {
        return {
            value: text,
            truncated: false,
        };
    }
    return {
        value: `${text.slice(0, maxChars).trimEnd()}…`,
        truncated: true,
    };
}

export function TranscriptionChunkList(props: {
    chunks: TranscriptionChunkListItem[];
    canRedo: boolean;
    onRedoChunk: (chunkIndex: number) => void;
}) {
    const [expandedChunkIndex, setExpandedChunkIndex] = useState<number | null>(null);

    if (props.chunks.length === 0) {
        return (
            <div className="py-1 text-xs text-slate-500">Select a run or start transcription.</div>
        );
    }

    return (
        <div className="min-h-0 flex h-full flex-col">
            <div className="min-h-0 flex-1 overflow-y-auto pr-1 space-y-2">
                {props.chunks.map((chunk) => {
                    const isExpanded = expandedChunkIndex === chunk.index;
                    const preview = previewText(chunk);
                    const displayedText = isExpanded ? chunk.text || preview.value : preview.value;
                    return (
                        <div
                            key={chunk.index}
                            className="rounded-xl border border-slate-800 bg-slate-950/40 p-2.5"
                        >
                            <div className="flex items-center justify-between gap-3">
                                <div className="flex items-center gap-2 min-w-0">
                                    <span className="font-mono text-caption">
                                        chunk {chunk.index}
                                    </span>
                                    <Badge tone={statusTone(chunk.status)}>{chunk.status}</Badge>
                                </div>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="secondary"
                                    onClick={() => props.onRedoChunk(chunk.index)}
                                    disabled={!props.canRedo}
                                    title="Redo this chunk"
                                    className="shrink-0"
                                >
                                    <IconRefresh className="h-3.5 w-3.5" />
                                    Redo
                                </Button>
                            </div>

                            {chunk.status === 'error' && chunk.error ? (
                                <div className="mt-2 text-xs text-rose-200/90 break-words">
                                    {chunk.error}
                                </div>
                            ) : null}

                            <div
                                className={cx(
                                    'mt-2 text-sm text-slate-200 break-words',
                                    !isExpanded && 'cursor-pointer',
                                )}
                                onClick={
                                    !isExpanded
                                        ? () => setExpandedChunkIndex(chunk.index)
                                        : undefined
                                }
                            >
                                {displayedText}
                                {!isExpanded && preview.truncated ? (
                                    <span className="ml-2 text-[10px] uppercase tracking-[0.08em] text-slate-500">
                                        Show more
                                    </span>
                                ) : null}
                                {isExpanded ? (
                                    <span
                                        className="ml-2 text-[10px] uppercase tracking-[0.08em] text-slate-500 cursor-pointer"
                                        onClick={() => setExpandedChunkIndex(null)}
                                    >
                                        Collapse
                                    </span>
                                ) : null}
                            </div>
                        </div>
                    );
                })}
            </div>
        </div>
    );
}
