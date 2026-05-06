import { IconChevronDown, IconX } from '@tabler/icons-react';

import { cx } from '@/shared/cx';
import { Button } from './Button';
import type { DropdownSelectItem } from './dropdownSelectTypes';
import { useDropdownSelectModel } from './useDropdownSelectModel';

export type { DropdownSelectItem } from './dropdownSelectTypes';

export function DropdownSelect(props: {
    label?: string;
    placeholder?: string;
    disabled?: boolean;
    title?: string;
    size?: 'sm' | 'md';
    showSelectedSublabel?: boolean;
    searchable?: boolean;
    searchPlaceholder?: string;
    items: DropdownSelectItem[];
    valueId: string | null;
    onChange: (nextId: string) => void;
    onClear?: () => void;
    onOpen?: () => void;
}) {
    const placeholder = props.placeholder ?? '(select)';
    const size = props.size ?? 'md';
    const showSelectedSublabel = props.showSelectedSublabel ?? true;
    const searchable = props.searchable ?? props.items.length > 8;

    const model = useDropdownSelectModel({
        searchable,
        items: props.items,
        valueId: props.valueId,
        onChange: props.onChange,
        onOpen: props.onOpen,
    });

    const { rootRef, searchRef, listRef } = model.refs;
    const { open, query, activeId } = model.state;
    const { selected, filtered } = model.data;
    const { setActiveId, setQuery, toggleOpen } = model.actions;

    return (
        <div
            className={cx('w-full min-w-0', size === 'sm' ? 'space-y-1.5' : 'space-y-2')}
            ref={rootRef}
        >
            {props.label ? (
                <div className="text-[10px] font-bold uppercase tracking-[0.15em] text-slate-500">
                    {props.label}
                </div>
            ) : null}

            <div className="relative">
                <button
                    type="button"
                    disabled={props.disabled}
                    title={props.title}
                    aria-expanded={open}
                    onClick={toggleOpen}
                    className={cx(
                        'w-full rounded-xl bg-slate-900/60 border border-slate-800 text-slate-100 text-left',
                        size === 'sm' ? 'px-3 py-1.5 text-xs' : 'px-3 py-2 text-sm',
                        'focus:outline-none focus:ring-2 focus:ring-emerald-500/60',
                        'transition-colors hover:bg-slate-900/80 hover:border-slate-700',
                        'disabled:opacity-50 disabled:cursor-not-allowed',
                    )}
                >
                    <div className="flex items-center justify-between gap-3">
                        <div className="min-w-0">
                            <div className="truncate">
                                {selected ? selected.label : placeholder}
                            </div>
                            {showSelectedSublabel && selected?.sublabel ? (
                                <div
                                    className={cx(
                                        'truncate text-[10px] text-slate-500',
                                        size === 'sm' ? 'mt-0' : 'mt-0.5',
                                    )}
                                >
                                    {selected.sublabel}
                                </div>
                            ) : null}
                        </div>
                        <IconChevronDown
                            className={cx(
                                size === 'sm'
                                    ? 'h-3.5 w-3.5 text-slate-400 transition-transform'
                                    : 'h-4 w-4 text-slate-400 transition-transform',
                                open && 'rotate-180',
                            )}
                        />
                    </div>
                </button>

                {open ? (
                    <div className="absolute z-50 mt-2 w-full rounded-2xl border border-slate-800 bg-slate-950/85 backdrop-blur shadow-[0_12px_24px_rgba(0,0,0,0.45)] p-2">
                        {props.onClear && props.valueId ? (
                            <div className="flex items-center justify-between gap-2 pb-2">
                                <div className="text-[10px] font-bold uppercase tracking-[0.15em] text-slate-600">
                                    Selection
                                </div>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="ghost"
                                    onClick={props.onClear}
                                >
                                    <IconX className="h-4 w-4" />
                                    Clear
                                </Button>
                            </div>
                        ) : null}

                        {searchable ? (
                            <input
                                ref={searchRef}
                                value={query}
                                onChange={(e) => setQuery(e.currentTarget.value)}
                                placeholder={props.searchPlaceholder ?? 'Type to filter…'}
                                className="w-full rounded-xl bg-slate-900/60 border border-slate-800 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-emerald-500/60"
                            />
                        ) : null}

                        <div
                            ref={listRef}
                            role="listbox"
                            className={cx(
                                'mt-2 max-h-80 overflow-y-auto rounded-xl space-y-1',
                                'focus:outline-none',
                            )}
                        >
                            {filtered.length === 0 ? (
                                <div className="px-3 py-2 text-sm text-slate-500">No matches</div>
                            ) : null}

                            {filtered.map((it) => {
                                const active = it.id === activeId;
                                const selected = it.id === props.valueId;
                                return (
                                    <button
                                        key={it.id}
                                        type="button"
                                        role="option"
                                        aria-selected={selected}
                                        disabled={it.disabled}
                                        data-id={it.id}
                                        onMouseEnter={() => setActiveId(it.id)}
                                        onClick={() => {
                                            if (it.disabled) return;
                                            props.onChange(it.id);
                                            model.actions.setOpen(false);
                                        }}
                                        className={cx(
                                            'w-full text-left px-3 py-2 rounded-xl border border-transparent',
                                            'disabled:opacity-50 disabled:cursor-not-allowed',
                                            active
                                                ? 'bg-emerald-500/10 border-emerald-400/30'
                                                : 'hover:bg-white/5 hover:border-white/10',
                                            selected && 'border-emerald-400/35',
                                        )}
                                    >
                                        <div className="truncate text-sm text-slate-100">
                                            {it.label}
                                        </div>
                                        {it.sublabel ? (
                                            <div className="mt-0.5 truncate text-[10px] text-slate-500">
                                                {it.sublabel}
                                            </div>
                                        ) : null}
                                    </button>
                                );
                            })}
                        </div>
                    </div>
                ) : null}
            </div>
        </div>
    );
}
