import { IconAlertTriangle, IconPlayerPlay, IconPlayerStop } from '@tabler/icons-react';
import { useRecorderWorkspaceHeaderModel } from '@/features/recorder/model/useRecorderWorkspaceHeaderModel';
import type {
    RecorderScreenActions,
    RecorderScreenData,
    RecorderScreenSettings,
} from '@/features/recorder/ui/RecorderScreen';
import { OutputDirRow } from '@/features/recorder/ui/recording/OutputDirRow';
import { Button } from '@/shared/ui/Button';

export function RecorderWorkspaceHeader(props: {
    settings: RecorderScreenSettings;
    data: RecorderScreenData;
    actions: RecorderScreenActions;
}) {
    const model = useRecorderWorkspaceHeaderModel(props);

    return (
        <header className="p-5 pb-2">
            <div className="flex items-start justify-between gap-4">
                <div className="min-w-0 flex-1">
                    <OutputDirRow {...model.outputDirRowProps} />
                </div>

                <div className="shrink-0 flex items-center gap-4">
                    <div className="flex flex-col items-end">
                        <div className="text-eyebrow">Session Timer</div>
                        <div className="font-mono text-xl font-bold tabular-nums">
                            {model.timerLabel}
                        </div>
                    </div>

                    <div className="flex gap-3">
                        <Button
                            type="button"
                            variant={model.primaryVariant}
                            size="lg"
                            onClick={model.onPrimaryClick}
                            disabled={model.startDisabled}
                            loading={model.isStopping}
                        >
                            {model.isBusy ? (
                                <IconPlayerStop className="h-4 w-4" />
                            ) : (
                                <IconPlayerPlay className="h-4 w-4" />
                            )}
                            {model.primaryLabel}
                        </Button>
                        {model.isStopping ? (
                            <Button
                                type="button"
                                variant="danger"
                                size="lg"
                                onClick={model.onForceStop}
                            >
                                <IconAlertTriangle className="h-4 w-4" />
                                Force stop
                            </Button>
                        ) : null}
                    </div>
                </div>
            </div>
        </header>
    );
}
