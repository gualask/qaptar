import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { openPath } from '@tauri-apps/plugin-opener';
import { useCallback } from 'react';
import { transcriptionGetRunsDir } from '@/shared/api';

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type Options = {
    safeInvoke: SafeInvoke;
    outputWavPath: string | null;
    runStatePath: string | null;
    setWavPath: (path: string | null) => void;
    onSelectRunPath: (path: string) => Promise<void> | void;
};

function parentDirPath(path: string): string | null {
    const trimmed = path.trim().replace(/[\\/]+$/, '');
    if (!trimmed) return null;
    const lastSlash = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
    if (lastSlash < 0) return null;
    if (lastSlash === 0) return trimmed.slice(0, 1);
    if (lastSlash === 2 && /^[A-Za-z]:[\\/]/.test(trimmed)) return trimmed.slice(0, 3);
    return trimmed.slice(0, lastSlash);
}

function finalTranscriptPath(runStatePath: string): string | null {
    const trimmed = runStatePath.trim();
    if (!trimmed) return null;
    const lastSlash = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
    const lastDot = trimmed.lastIndexOf('.');
    if (lastDot <= lastSlash) return `${trimmed}.final.txt`;
    return `${trimmed.slice(0, lastDot)}.final.txt`;
}

export function useTranscriptionFileActions(opts: Options) {
    const { safeInvoke, outputWavPath, runStatePath, setWavPath, onSelectRunPath } = opts;

    const openPathSafely = useCallback(
        async (path: string) => {
            const trimmedPath = path.trim();
            if (!trimmedPath) return;
            await safeInvoke('opener.open_path', () => openPath(trimmedPath));
        },
        [safeInvoke],
    );

    const chooseWav = useCallback(async () => {
        const selected = await openDialog({
            directory: false,
            multiple: false,
            title: 'Choose WAV to transcribe',
            filters: [{ name: 'WAV', extensions: ['wav'] }],
        });
        if (typeof selected !== 'string') return;
        setWavPath(selected);
    }, [setWavPath]);

    const chooseRunState = useCallback(async () => {
        const runsDirPath = await safeInvoke('transcription_get_runs_dir', transcriptionGetRunsDir);
        const selected = await openDialog({
            directory: false,
            multiple: false,
            title: 'Choose transcription run state',
            filters: [{ name: 'Run state JSON', extensions: ['json'] }],
            defaultPath: runsDirPath ?? undefined,
        });
        if (typeof selected !== 'string') return;
        await onSelectRunPath(selected);
    }, [onSelectRunPath, safeInvoke]);

    const openOutputDir = useCallback(async () => {
        const outputDirPath = parentDirPath(outputWavPath ?? '');
        if (!outputDirPath) return;
        await openPathSafely(outputDirPath);
    }, [openPathSafely, outputWavPath]);

    const openRunTranscript = useCallback(async () => {
        const finalPath = finalTranscriptPath(runStatePath ?? '');
        if (!finalPath) return;
        await openPathSafely(finalPath);
    }, [openPathSafely, runStatePath]);

    return {
        chooseWav,
        chooseRunState,
        openOutputDir,
        openRunTranscript,
    };
}
