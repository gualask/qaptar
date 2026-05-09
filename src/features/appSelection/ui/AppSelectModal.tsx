import { IconLoader2, IconX } from '@tabler/icons-react';
import { useAppSelectModal } from '@/features/appSelection/model/useAppSelectModal';
import { cx } from '@/shared/cx';
import { useEscapeToClose } from '@/shared/hooks/useEscapeToClose';
import type { AppSelector, RecordingState } from '@/types';
import { AppSelectList } from './AppSelectList';

export function AppSelectModal(props: {
    open: boolean;
    recordingState: RecordingState | null;
    initialSelection?: AppSelector | null;
    onClose: () => void;
    onStart: (selection: AppSelector) => Promise<void>;
    onCancel: () => void;
}) {
    const model = useAppSelectModal(props);
    const { selection, setSelection, waiting, isError, errorMessage, canStart, label } = model;

    useEscapeToClose(props.open && !waiting, props.onClose);

    if (!props.open) return null;

    return (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
            <div className="absolute inset-0 bg-black/80 backdrop-blur-sm" />

            <div className="relative z-10 w-full max-w-2xl bg-slate-950/60 backdrop-blur-2xl border border-white/10 rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
                <div className="p-6 pb-2">
                    <div className="flex items-center justify-between mb-4 gap-4">
                        <div>
                            <h2 className="text-2xl font-bold tracking-tight text-white">
                                Select app to record
                            </h2>
                            <p className="text-sm text-slate-400">
                                Qaptar will wait until it detects audio from the selected app, then
                                start recording.
                            </p>
                        </div>
                        <button
                            type="button"
                            aria-label="Close"
                            onClick={props.onClose}
                            disabled={waiting}
                            className={cx(
                                'text-slate-400 hover:text-white transition-colors rounded-lg p-2',
                                'disabled:opacity-50 disabled:cursor-not-allowed',
                            )}
                        >
                            <IconX className="h-5 w-5" />
                        </button>
                    </div>
                </div>

                {waiting ? (
                    <div className="px-6 pb-6">
                        <div className="rounded-xl border border-white/10 bg-black/30 p-5">
                            <div className="flex items-center gap-3 text-slate-200">
                                <IconLoader2 className="h-5 w-5 animate-spin text-emerald-300" />
                                <div className="flex-1">
                                    <div className="font-semibold">Waiting for app audio…</div>
                                    <div className="text-xs text-slate-500 truncate">{label}</div>
                                </div>
                            </div>
                        </div>
                    </div>
                ) : (
                    <>
                        {isError ? (
                            <div className="px-6 pb-4">
                                <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-sm text-rose-200">
                                    <div className="font-semibold mb-1">
                                        Recording failed to start
                                    </div>
                                    {errorMessage ? (
                                        <div className="text-rose-300/90">{errorMessage}</div>
                                    ) : null}
                                </div>
                            </div>
                        ) : null}
                        <AppSelectList selectedApp={selection} onChangeSelectedApp={setSelection} />
                    </>
                )}

                <div className="p-6 border-t border-slate-800/60 bg-black/20 flex justify-end items-center gap-4">
                    <button
                        type="button"
                        onClick={model.onBackOrCancel}
                        className="px-6 py-2.5 text-sm font-semibold text-slate-400 hover:text-white transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                    >
                        Cancel
                    </button>
                    <button
                        type="button"
                        disabled={!canStart || waiting}
                        onClick={model.onStartClick}
                        className={cx(
                            'bg-emerald-500 hover:bg-emerald-400 text-slate-950 px-8 py-2.5 rounded-lg text-sm font-bold transition-all',
                            'shadow-[0_0_20px_rgba(16,185,129,0.25)] active:scale-95',
                            'disabled:opacity-50 disabled:cursor-not-allowed disabled:hover:bg-emerald-500',
                        )}
                    >
                        Select app
                    </button>
                </div>
            </div>
        </div>
    );
}
