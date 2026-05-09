import { IconSearch } from '@tabler/icons-react';
import { useAppSelectList } from '@/features/appSelection/model/useAppSelectList';
import { cx } from '@/shared/cx';
import type { AppSelector } from '@/types';
import { AppSelectRow } from './AppSelectRow';

export function AppSelectList(props: {
    selectedApp: AppSelector | null;
    onChangeSelectedApp: (next: AppSelector | null) => void;
}) {
    const model = useAppSelectList(props);

    const searchPlaceholder = 'IconSearch by name or path…';
    const sel = props.selectedApp;
    const selectionExists = sel != null;

    return (
        <div className="w-full flex flex-col min-h-0">
            <div className="px-6 pb-2">
                <div className="flex flex-wrap items-center justify-between gap-3 mb-4">
                    {selectionExists ? (
                        <button
                            type="button"
                            onClick={model.clearSelection}
                            className="text-xs font-semibold text-slate-400 hover:text-white transition-colors"
                        >
                            Clear selection
                        </button>
                    ) : null}
                </div>

                <div className="relative group">
                    <div className="absolute inset-y-0 left-0 pl-4 flex items-center pointer-events-none text-emerald-400">
                        <IconSearch className="h-5 w-5" />
                    </div>
                    <input
                        value={model.query}
                        onChange={(e) => model.setQuery(e.currentTarget.value)}
                        placeholder={searchPlaceholder}
                        className={cx(
                            'block w-full pl-11 pr-4 py-3 rounded-lg',
                            'bg-slate-900/40 border border-slate-800 text-white placeholder:text-slate-500',
                            'focus:ring-2 focus:ring-emerald-400/70 focus:border-transparent transition-all outline-none',
                        )}
                    />
                </div>
            </div>

            <div className="px-6 py-4">
                <div className="flex items-center justify-between bg-slate-900/25 p-4 rounded-lg border border-slate-800/60">
                    <div className="flex flex-col">
                        <p className="text-sm font-bold text-white uppercase tracking-wider">
                            Filter by active audio
                        </p>
                        <p className="text-xs text-slate-400">
                            Only show applications currently outputting sound
                        </p>
                    </div>
                    <label className="relative flex h-[28px] w-[48px] cursor-pointer items-center rounded-full border-none bg-slate-700 p-0.5 transition-colors duration-200 has-[:checked]:bg-emerald-500">
                        <input
                            className="peer sr-only"
                            type="checkbox"
                            checked={model.onlyActiveAudio}
                            onChange={(e) => model.changeOnlyActiveAudio(e.currentTarget.checked)}
                        />
                        <div className="h-[24px] w-[24px] rounded-full bg-white shadow-md transition-transform duration-200 ease-back-out peer-checked:translate-x-5" />
                    </label>
                </div>
            </div>

            <div
                className={cx(
                    'flex-1 overflow-y-auto px-2 mx-4 mb-4 min-h-0',
                    '[&::-webkit-scrollbar]:w-1.5',
                    '[&::-webkit-scrollbar-track]:bg-slate-800/30 [&::-webkit-scrollbar-track]:rounded-full',
                    '[&::-webkit-scrollbar-thumb]:bg-slate-700 [&::-webkit-scrollbar-thumb]:rounded-full',
                    '[&::-webkit-scrollbar-thumb:hover]:bg-emerald-500',
                )}
            >
                <div className="px-4 py-2 text-[10px] font-bold text-slate-500 uppercase tracking-[0.2em]">
                    {model.onlyActiveAudio ? 'Active apps' : 'Apps'}
                </div>

                <div className="space-y-1">
                    {model.appListItems.map((a) => {
                        const selected = model.selectedAppKey === a.key;
                        const activeCount = a.pids.filter((pid) => model.activeSet.has(pid)).length;
                        const active = activeCount > 0;

                        return (
                            <AppSelectRow
                                key={a.key}
                                entry={a}
                                selected={selected}
                                active={active}
                                showSelectedNotActive={model.onlyActiveAudio && selected && !active}
                                onSelect={() => model.selectApp(a)}
                            />
                        );
                    })}

                    {model.appListItems.length === 0 ? (
                        <div className="px-4 py-3 text-sm text-slate-500">No matches</div>
                    ) : null}
                </div>
            </div>
        </div>
    );
}
