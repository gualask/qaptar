import { IconExternalLink, IconFolderOpen, IconSettings } from '@tabler/icons-react';
import { splitPathForDisplay } from '@/shared/pathDisplay';
import { Button } from '@/shared/ui/Button';
import { PathDisplayRow } from '@/shared/ui/PathDisplayRow';

export function OutputDirRow(props: {
    outputDir: string;
    effectiveOutputDir: string;
    outputDirResolveError: string;
    onChooseOutputDir: () => void;
    onOpenOutputDir: () => void;
}) {
    const pathForDisplay =
        props.effectiveOutputDir.trim() !== ''
            ? props.effectiveOutputDir
            : props.outputDir.trim() !== ''
              ? props.outputDir
              : '';
    const split = splitPathForDisplay(pathForDisplay, '(default)');
    const secondaryPath = props.outputDirResolveError ? '(path unavailable)' : split.parent;

    return (
        <PathDisplayRow
            icon={<IconFolderOpen className="h-4 w-4" />}
            primaryText={split.name}
            secondaryText={secondaryPath}
            actions={
                <>
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={props.onChooseOutputDir}
                    >
                        <IconSettings className="h-3.5 w-3.5" />
                        Change
                    </Button>
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={props.onOpenOutputDir}
                        disabled={!!props.outputDirResolveError}
                        title="Open folder"
                    >
                        <IconExternalLink className="h-3.5 w-3.5" />
                        Open
                    </Button>
                </>
            }
        />
    );
}
