import { IconRotate, IconTool } from '@tabler/icons-react';
import type {
    RecorderScreenActions,
    RecorderScreenData,
    RecorderScreenSettings,
} from '@/features/recorder/ui/RecorderScreen';
import { MicRow } from '@/features/recorder/ui/recording/MicRow';
import { OutputDeviceRow } from '@/features/recorder/ui/recording/OutputDeviceRow';
import { ProfileRow } from '@/features/recorder/ui/recording/ProfileRow';
import { TargetRow } from '@/features/recorder/ui/recording/TargetRow';
import { Button } from '@/shared/ui/Button';
import { Section } from '@/shared/ui/Section';

export function RecorderSidebar(props: {
    settings: RecorderScreenSettings;
    data: RecorderScreenData;
    actions: RecorderScreenActions;
}) {
    return (
        <div className="space-y-5">
            <TargetRow
                isWindows={props.settings.isWindows}
                captureMode={props.settings.captureMode}
                onChangeCaptureMode={props.actions.onChangeCaptureMode}
            />
            <OutputDeviceRow
                isWindows={props.settings.isWindows}
                devices={props.data.renderDevices}
                renderDeviceId={props.settings.renderDeviceId}
                disabled={
                    props.data.recordingState?.type === 'Recording' ||
                    props.data.recordingState?.type === 'Starting' ||
                    props.data.recordingState?.type === 'Stopping'
                }
                onChangeRenderDeviceId={props.actions.onChangeRenderDeviceId}
            />
            <ProfileRow
                profile={props.settings.profile}
                onChangeProfile={props.actions.onChangeProfile}
            />
            <MicRow
                isWindows={props.settings.isWindows}
                micMode={props.settings.micMode}
                onChangeMicMode={props.actions.onChangeMicMode}
            />

            <Section title="Tools">
                <div className="flex flex-wrap gap-2">
                    <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        onClick={props.actions.onRepairWav}
                    >
                        <IconTool className="h-3.5 w-3.5" />
                        Repair WAV…
                    </Button>
                    {props.data.recordingState?.type === 'Error' ? (
                        <Button
                            type="button"
                            size="sm"
                            variant="secondary"
                            onClick={props.actions.onResetRecording}
                        >
                            <IconRotate className="h-3.5 w-3.5" />
                            Reset error
                        </Button>
                    ) : null}
                </div>
            </Section>
        </div>
    );
}
