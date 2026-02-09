import { Bug } from "lucide-react";

import type {
  RecorderScreenActions,
  RecorderScreenData,
  RecorderScreenSettings,
} from "@/features/recorder/ui/RecorderScreen";
import { Button } from "@/shared/ui/Button";
import { Section } from "@/shared/ui/Section";
import { MicRow } from "@/features/recorder/ui/recording/MicRow";
import { OutputDeviceRow } from "@/features/recorder/ui/recording/OutputDeviceRow";
import { ProfileRow } from "@/features/recorder/ui/recording/ProfileRow";
import { TargetRow } from "@/features/recorder/ui/recording/TargetRow";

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
          props.data.recordingState?.type === "Recording" ||
          props.data.recordingState?.type === "Starting"
        }
        onChangeRenderDeviceId={props.actions.onChangeRenderDeviceId}
      />
      <ProfileRow profile={props.settings.profile} onChangeProfile={props.actions.onChangeProfile} />
      <MicRow micMode={props.settings.micMode} onChangeMicMode={props.actions.onChangeMicMode} />

      <Section title="Tools">
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            size="sm"
            variant={props.settings.debugLogEnabled ? "secondary" : "ghost"}
            onClick={() => props.actions.onToggleDebugLog(!props.settings.debugLogEnabled)}
          >
            <Bug className="h-4 w-4" />
            Debug log: {props.settings.debugLogEnabled ? "On" : "Off"}
          </Button>
          <Button type="button" size="sm" variant="secondary" onClick={props.actions.onRepairWav}>
            Repair WAV…
          </Button>
          {props.data.recordingState?.type === "Error" ? (
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={props.actions.onResetRecording}
            >
              Reset Error
            </Button>
          ) : null}
        </div>
      </Section>
    </div>
  );
}
