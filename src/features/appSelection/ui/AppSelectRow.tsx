import { IconAppWindow, IconCircleCheck, IconCircle } from '@tabler/icons-react';
import type { AppEntry } from '@/features/appSelection/appEntries';
import { cx } from '@/shared/cx';

export function AppSelectRow(props: {
    entry: AppEntry;
    selected: boolean;
    active: boolean;
    showSelectedNotActive: boolean;
    onSelect: () => void;
}) {
    const { entry, selected, active } = props;
    const title = entry.display;
    const subtitle = entry.exe_path ?? entry.name;

    return (
        <button
            type="button"
            onClick={props.onSelect}
            className={cx(
                'group w-full flex items-center gap-4 px-4 min-h-[72px] py-3 rounded-lg cursor-pointer transition',
                'hover:shadow-[inset_0_0_15px_rgba(16,185,129,0.06)]',
                selected
                    ? 'bg-emerald-500/10 border border-emerald-400/30'
                    : 'hover:bg-slate-900/40 border border-transparent',
            )}
        >
            <div
                className={cx(
                    'flex items-center justify-center rounded-lg shrink-0 size-12',
                    selected
                        ? 'bg-emerald-500/20 text-emerald-300 shadow-[0_0_15px_rgba(16,185,129,0.18)]'
                        : 'bg-slate-900 text-slate-400',
                )}
            >
                <IconAppWindow className="h-5 w-5" />
            </div>

            <div className="flex flex-col justify-center flex-1 min-w-0 text-left">
                <div className="flex items-center gap-2">
                    <p
                        className={cx(
                            'text-base leading-none truncate',
                            selected ? 'text-white font-bold' : 'text-slate-200 font-semibold',
                        )}
                    >
                        {title}
                    </p>
                    {active ? (
                        <span className="flex h-2 w-2 rounded-full bg-emerald-400 animate-pulse" />
                    ) : null}
                </div>
                <p className="text-slate-500 text-xs font-normal leading-normal truncate mt-1">
                    {subtitle}
                    {props.showSelectedNotActive ? ' (selected, not active)' : ''}
                </p>
            </div>

            <div className="shrink-0">
                {selected ? (
                    <IconCircleCheck className="h-5 w-5 text-emerald-400" />
                ) : (
                    <IconCircle className="h-5 w-5 text-slate-700 opacity-0 group-hover:opacity-100 transition-opacity" />
                )}
            </div>
        </button>
    );
}
