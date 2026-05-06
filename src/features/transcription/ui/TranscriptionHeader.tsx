import { ExternalLink, FileAudio, Play, Settings2, Square } from 'lucide-react';
import { splitPathForDisplay } from '@/shared/pathDisplay';
import { Button } from '@/shared/ui/Button';
import { PathInputCard } from '@/shared/ui/PathInputCard';

export function TranscriptionHeader(props: {
    isRunning: boolean;
    cancelRequested: boolean;
    canStart: boolean;
    primaryActionLabel: 'Start' | 'Resume';
    selectedInputPath: string;
    runInputPath: string | null;
    hasSelectedRun: boolean;
    onChooseInputWav: () => void;
    onOpenOutputDir: () => void;
    onStart: () => void;
    onCancel: () => void;
}) {
    const inputPathForDisplay =
        props.selectedInputPath.trim() !== ''
            ? props.selectedInputPath
            : (props.runInputPath ?? '');
    const splitInputPath = splitPathForDisplay(inputPathForDisplay, '(no file selected)');

    return (
        <header className="p-5 pb-3 shrink-0">
            <div className="flex items-start justify-between gap-4">
                <div className="min-w-0 flex-1">
                    <PathInputCard
                        icon={<FileAudio className="h-4 w-4" />}
                        primaryText={splitInputPath.name}
                        secondaryText={splitInputPath.parent}
                        actions={
                            <>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    size="sm"
                                    onClick={props.onChooseInputWav}
                                    disabled={props.isRunning}
                                >
                                    <Settings2 className="h-3.5 w-3.5" />
                                    Change
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    size="sm"
                                    onClick={props.onOpenOutputDir}
                                    disabled={
                                        !props.hasSelectedRun && inputPathForDisplay.length === 0
                                    }
                                    title="Open output folder"
                                >
                                    <ExternalLink className="h-3.5 w-3.5" />
                                    Output folder
                                </Button>
                            </>
                        }
                    />
                </div>

                <div className="shrink-0 flex flex-col items-end gap-2 pt-1">
                    <Button
                        type="button"
                        variant={props.isRunning ? 'danger' : 'primary'}
                        size="lg"
                        onClick={props.isRunning ? props.onCancel : props.onStart}
                        disabled={
                            (props.isRunning && props.cancelRequested) ||
                            (!props.isRunning && !props.canStart)
                        }
                    >
                        {props.isRunning ? (
                            <Square className="h-4 w-4" />
                        ) : (
                            <Play className="h-4 w-4" />
                        )}
                        {props.isRunning
                            ? props.cancelRequested
                                ? 'Cancelling…'
                                : 'Cancel'
                            : props.primaryActionLabel}
                    </Button>
                </div>
            </div>
        </header>
    );
}
