import { IconChevronDown, IconChevronUp, IconX } from '@tabler/icons-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Button } from '@/shared/ui/Button';
import { Panel } from '@/shared/ui/Panel';
import type { LogEntry } from '@/types';

const EMPTY_LOGS_TEXT = 'No logs yet.';
const BADGE_STYLE_BY_LEVEL = {
    error: 'text-rose-200 border-rose-500/40 bg-rose-500/10',
    warn: 'text-amber-200 border-amber-500/40 bg-amber-500/10',
} as const;

function normalizedLevel(level: LogEntry['level']) {
    return String(level).toLowerCase();
}

function levelLabel(level: LogEntry['level']) {
    return normalizedLevel(level).toUpperCase();
}

function formatLogTime(tsMs: number) {
    return new Date(tsMs).toLocaleTimeString();
}

function collectSeverityBadges(logs: LogEntry[]) {
    let hasError = false;
    let hasWarn = false;

    for (const entry of logs) {
        const level = normalizedLevel(entry.level);
        if (level === 'error') {
            hasError = true;
            continue;
        }
        if (level === 'warn' || level === 'warning') {
            hasWarn = true;
        }
    }

    const badges: Array<{ label: string; className: string }> = [];
    if (hasError) badges.push({ label: 'ERROR', className: BADGE_STYLE_BY_LEVEL.error });
    if (hasWarn) badges.push({ label: 'WARN', className: BADGE_STYLE_BY_LEVEL.warn });
    return badges;
}

function levelClass(level: LogEntry['level']) {
    const value = normalizedLevel(level);
    if (value === 'error') return 'text-rose-300';
    if (value === 'warn' || value === 'warning') return 'text-amber-200';
    if (value === 'info') return 'text-slate-300';
    return 'text-slate-300';
}

type LogsPanelProps = {
    title?: string;
    logs: LogEntry[];
    onClear?: () => void;
    heightClassName?: string;
    collapsible?: boolean;
    defaultCollapsed?: boolean;
    autoExpandOnError?: boolean;
};

export function LogsPanel(props: LogsPanelProps) {
    const title = props.title ?? 'System trace';
    const collapsible = props.collapsible ?? false;
    const scrollContainerRef = useRef<HTMLDivElement | null>(null);
    const [stickToBottom, setStickToBottom] = useState(true);
    const [collapsed, setCollapsed] = useState<boolean>(
        collapsible ? (props.defaultCollapsed ?? false) : false,
    );
    const hasLogs = props.logs.length > 0;
    const previousLogCountRef = useRef(props.logs.length);
    const lastLog = useMemo(() => props.logs[props.logs.length - 1] ?? null, [props.logs]);
    const severityBadges = useMemo(() => collectSeverityBadges(props.logs), [props.logs]);

    useEffect(() => {
        if (!collapsible) return;

        const previousCount = previousLogCountRef.current;
        const nextCount = props.logs.length;
        if (nextCount <= previousCount) {
            previousLogCountRef.current = nextCount;
            return;
        }

        const appended = props.logs.slice(previousCount);
        previousLogCountRef.current = nextCount;

        if (!collapsed) return;

        if (
            props.autoExpandOnError &&
            appended.some((entry) => normalizedLevel(entry.level) === 'error')
        ) {
            setCollapsed(false);
        }
    }, [collapsed, collapsible, props.autoExpandOnError, props.logs]);

    useEffect(() => {
        const scrollContainer = scrollContainerRef.current;
        if (!scrollContainer) return;
        if (collapsed) return;
        if (!stickToBottom) return;
        scrollContainer.scrollTop = scrollContainer.scrollHeight;
    }, [collapsed, stickToBottom]);

    const onScroll = useCallback((e: React.UIEvent<HTMLDivElement>) => {
        const scrollContainer = e.currentTarget;
        const threshold = 24;
        const atBottom =
            scrollContainer.scrollHeight -
                scrollContainer.scrollTop -
                scrollContainer.clientHeight <=
            threshold;
        setStickToBottom(atBottom);
    }, []);

    return (
        <Panel className="overflow-hidden" variant="solid">
            <div className="flex items-center justify-between gap-3 px-3 py-2 border-b border-slate-800/80">
                <h3 className="text-[10px] font-bold uppercase tracking-[0.15em] text-slate-500">
                    {title}
                </h3>
                <div className="flex items-center gap-2">
                    {severityBadges.map((badge) => (
                        <span
                            key={badge.label}
                            className={`text-[10px] font-mono tabular-nums rounded-md border px-1.5 py-0.5 ${badge.className}`}
                        >
                            {badge.label}
                        </span>
                    ))}
                    {props.onClear && !collapsed ? (
                        <Button
                            type="button"
                            size="sm"
                            variant="secondary"
                            onClick={props.onClear}
                            disabled={!hasLogs}
                        >
                            <IconX className="h-3.5 w-3.5" />
                            Clear
                        </Button>
                    ) : null}
                    {collapsible ? (
                        <Button
                            type="button"
                            size="icon"
                            variant="ghost"
                            onClick={() => setCollapsed((current) => !current)}
                            title={collapsed ? 'Expand logs' : 'Collapse logs'}
                            aria-label={collapsed ? 'Expand logs' : 'Collapse logs'}
                        >
                            {collapsed ? (
                                <IconChevronUp className="h-3.5 w-3.5" />
                            ) : (
                                <IconChevronDown className="h-3.5 w-3.5" />
                            )}
                        </Button>
                    ) : null}
                </div>
            </div>

            {collapsed ? (
                <div className="px-3 py-2 text-xs">
                    {lastLog ? (
                        <div className="truncate">
                            <span className="text-slate-500">
                                [{formatLogTime(lastLog.ts_ms)}]{' '}
                            </span>
                            <span className={levelClass(lastLog.level)}>
                                {levelLabel(lastLog.level)}
                            </span>
                            <span className="text-slate-500">: </span>
                            <span className="text-slate-300">{lastLog.message}</span>
                        </div>
                    ) : (
                        <div className="text-slate-600">{EMPTY_LOGS_TEXT}</div>
                    )}
                </div>
            ) : (
                <div className="p-3">
                    <div
                        ref={scrollContainerRef}
                        onScroll={onScroll}
                        className={[
                            props.heightClassName ?? 'h-44',
                            'overflow-y-auto font-mono text-xs text-slate-300',
                        ].join(' ')}
                    >
                        {!hasLogs ? (
                            <div className="text-slate-600">{EMPTY_LOGS_TEXT}</div>
                        ) : (
                            props.logs.map((l, idx) => {
                                return (
                                    // biome-ignore lint/suspicious/noArrayIndexKey: append-only log list, no reordering
                                    <div key={`${l.ts_ms}-${idx}`} className="whitespace-pre-wrap">
                                        <span className="text-slate-500">
                                            [{formatLogTime(l.ts_ms)}]{' '}
                                        </span>
                                        <span className={levelClass(l.level)}>
                                            {levelLabel(l.level)}
                                        </span>
                                        <span className="text-slate-500">: </span>
                                        <span>{l.message}</span>
                                        {l.path ? (
                                            <span className="text-slate-500"> ({l.path})</span>
                                        ) : null}
                                    </div>
                                );
                            })
                        )}
                    </div>
                </div>
            )}
        </Panel>
    );
}
