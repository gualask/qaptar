import { IconChevronDown } from '@tabler/icons-react';
import { type PropsWithChildren, type ReactNode, useId, useState } from 'react';

import { cx } from '@/shared/cx';

export function Section(
    props: PropsWithChildren<{
        title: string;
        className?: string;
        titleRight?: ReactNode;
        collapsible?: boolean;
        defaultOpen?: boolean;
    }>,
) {
    const collapsible = props.collapsible ?? false;
    const [open, setOpen] = useState(props.defaultOpen ?? !collapsible);
    const bodyId = useId();

    const titleNode = (
        <span className="text-eyebrow group-hover:text-slate-100">{props.title}</span>
    );

    return (
        <div className={cx('space-y-2', props.className)}>
            <div className="flex items-center justify-between gap-3">
                {collapsible ? (
                    <button
                        type="button"
                        onClick={() => setOpen((v) => !v)}
                        aria-expanded={open}
                        aria-controls={bodyId}
                        className="group flex min-w-0 flex-1 items-center gap-1.5 rounded-md text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400/60"
                    >
                        <IconChevronDown
                            className={cx(
                                'h-3 w-3 shrink-0 text-slate-600 transition-transform duration-200 ease-out-quint group-hover:text-slate-400',
                                open ? 'rotate-0' : '-rotate-90',
                            )}
                        />
                        {titleNode}
                    </button>
                ) : (
                    <div className="text-eyebrow">{props.title}</div>
                )}
                {props.titleRight ? <div className="shrink-0">{props.titleRight}</div> : null}
            </div>
            {!collapsible || open ? <div id={bodyId}>{props.children}</div> : null}
        </div>
    );
}
