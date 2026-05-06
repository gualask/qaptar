import { useEffect, useMemo, useRef, useState } from 'react';

import type { DropdownSelectItem } from './dropdownSelectTypes';

export function useDropdownSelectModel(props: {
    searchable: boolean;
    items: DropdownSelectItem[];
    valueId: string | null;
    onChange: (nextId: string) => void;
    onOpen?: () => void;
}) {
    const { onChange } = props;
    const rootRef = useRef<HTMLDivElement | null>(null);
    const searchRef = useRef<HTMLInputElement | null>(null);
    const listRef = useRef<HTMLDivElement | null>(null);

    const [open, setOpen] = useState(false);
    const [query, setQuery] = useState('');
    const [activeId, setActiveId] = useState<string | null>(null);
    const wasOpenRef = useRef(false);

    const selected = useMemo(() => {
        if (props.valueId == null) return null;
        return props.items.find((it) => it.id === props.valueId) ?? null;
    }, [props.items, props.valueId]);

    const filtered = useMemo(() => {
        const q = query.trim().toLowerCase();
        if (!props.searchable || !q) return props.items;
        return props.items.filter((it) => {
            const hay = (it.searchText ?? `${it.label} ${it.sublabel ?? ''}`).toLowerCase();
            return hay.includes(q);
        });
    }, [props.items, props.searchable, query]);

    useEffect(() => {
        if (!open) return;
        const onMouseDown = (e: MouseEvent) => {
            const el = rootRef.current;
            if (!el) return;
            const target = e.target as Node | null;
            if (!target) return;
            if (!el.contains(target)) setOpen(false);
        };
        window.addEventListener('mousedown', onMouseDown);
        return () => window.removeEventListener('mousedown', onMouseDown);
    }, [open]);

    useEffect(() => {
        const wasOpen = wasOpenRef.current;
        wasOpenRef.current = open;
        if (!open || wasOpen) return;

        setQuery('');
        const firstEnabledId =
            props.items.find((it) => !it.disabled)?.id ?? props.items[0]?.id ?? null;
        setActiveId(props.valueId ?? firstEnabledId);
        queueMicrotask(() => {
            if (props.searchable) searchRef.current?.focus();
        });
    }, [open, props.items, props.searchable, props.valueId]);

    useEffect(() => {
        if (!open) return;
        if (!activeId) return;
        const el = listRef.current?.querySelector<HTMLElement>(
            `[data-id="${CSS.escape(activeId)}"]`,
        );
        el?.scrollIntoView({ block: 'nearest' });
    }, [activeId, open]);

    useEffect(() => {
        if (!open) return;
        const onKeyDown = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                setOpen(false);
                return;
            }
            if (!filtered.length) return;

            const enabled = filtered.filter((it) => !it.disabled);
            if (!enabled.length) return;

            const currentIndex = enabled.findIndex((it) => it.id === activeId);
            if (e.key === 'ArrowDown') {
                e.preventDefault();
                const next = enabled[(currentIndex + 1 + enabled.length) % enabled.length];
                setActiveId(next.id);
                return;
            }
            if (e.key === 'ArrowUp') {
                e.preventDefault();
                const next = enabled[(currentIndex - 1 + enabled.length) % enabled.length];
                setActiveId(next.id);
                return;
            }
            if (e.key === 'Enter') {
                if (!activeId) return;
                const item = filtered.find((it) => it.id === activeId);
                if (!item || item.disabled) return;
                e.preventDefault();
                onChange(item.id);
                setOpen(false);
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [activeId, filtered, onChange, open]);

    function toggleOpen() {
        if (!open) props.onOpen?.();
        setOpen((v) => !v);
    }

    return {
        refs: { rootRef, searchRef, listRef },
        state: { open, query, activeId },
        data: { selected, filtered },
        actions: { setOpen, setQuery, setActiveId, toggleOpen },
    };
}
