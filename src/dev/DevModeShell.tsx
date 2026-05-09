import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';

import {
    WINDOW_INITIAL_HEIGHT,
    WINDOW_INITIAL_WIDTH,
    WINDOW_MIN_HEIGHT,
    WINDOW_MIN_WIDTH,
} from './window-constraints';

function isFullSizeMode(): boolean {
    const params = new URLSearchParams(window.location.search);
    return params.get('size') === 'full';
}

function useViewportTooSmall() {
    const [tooSmall, setTooSmall] = useState(() =>
        typeof window !== 'undefined'
            ? window.innerWidth < WINDOW_MIN_WIDTH || window.innerHeight < WINDOW_MIN_HEIGHT
            : false,
    );

    useEffect(() => {
        const onResize = () => {
            setTooSmall(
                window.innerWidth < WINDOW_MIN_WIDTH || window.innerHeight < WINDOW_MIN_HEIGHT,
            );
        };
        window.addEventListener('resize', onResize);
        return () => window.removeEventListener('resize', onResize);
    }, []);

    return tooSmall;
}

function FullSizeShell({ children }: { children: ReactNode }) {
    const tooSmall = useViewportTooSmall();

    useEffect(() => {
        const root = document.documentElement;
        const prevMinWidth = root.style.minWidth;
        const prevMinHeight = root.style.minHeight;
        root.style.minWidth = `${WINDOW_MIN_WIDTH}px`;
        root.style.minHeight = `${WINDOW_MIN_HEIGHT}px`;
        return () => {
            root.style.minWidth = prevMinWidth;
            root.style.minHeight = prevMinHeight;
        };
    }, []);

    return (
        <>
            {tooSmall ? (
                <div className="fixed inset-x-0 top-0 z-[1000] bg-amber-500/90 px-4 py-2 text-center text-xs font-bold text-amber-950 shadow">
                    Viewport below Tauri minimum ({WINDOW_MIN_WIDTH}×{WINDOW_MIN_HEIGHT}). Layout
                    bugs at this size do not reproduce in production.
                </div>
            ) : null}
            {children}
        </>
    );
}

function FixedSizeShell({ children }: { children: ReactNode }) {
    useEffect(() => {
        const html = document.documentElement;
        const body = document.body;
        const prev = {
            htmlMinWidth: html.style.minWidth,
            htmlMinHeight: html.style.minHeight,
            bodyWidth: body.style.width,
            bodyHeight: body.style.height,
            bodyOverflow: body.style.overflow,
        };
        html.style.minWidth = '';
        html.style.minHeight = '';
        body.style.width = `${WINDOW_INITIAL_WIDTH}px`;
        body.style.height = `${WINDOW_INITIAL_HEIGHT}px`;
        body.style.overflow = 'hidden';
        return () => {
            html.style.minWidth = prev.htmlMinWidth;
            html.style.minHeight = prev.htmlMinHeight;
            body.style.width = prev.bodyWidth;
            body.style.height = prev.bodyHeight;
            body.style.overflow = prev.bodyOverflow;
        };
    }, []);

    return <>{children}</>;
}

export function DevModeShell({ children }: { children: ReactNode }) {
    if (isFullSizeMode()) {
        return <FullSizeShell>{children}</FullSizeShell>;
    }
    return <FixedSizeShell>{children}</FixedSizeShell>;
}
