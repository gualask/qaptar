import { IconDeviceDesktop, IconMicrophone } from '@tabler/icons-react';

import type { LevelMeterSample } from '@/types';
import { LedMeter } from './LedMeter';

export function VerticalMeters(props: {
    outputSample: LevelMeterSample | null;
    micSample: LevelMeterSample | null;
    showMic: boolean;
    isRecording: boolean;
    renderGainDb: number;
    micGainDb: number;
    onChangeGainsDb: (next: { renderGainDb: number; micGainDb: number }) => void;
    micLow?: boolean;
}) {
    return (
        <div className="flex gap-3 h-full min-w-0">
            <LedMeter
                icon={<IconDeviceDesktop className="h-5 w-5" />}
                label="System"
                accentClassName="text-emerald-400"
                variant="system"
                sample={props.outputSample}
                isRecording={props.isRecording}
                gainDb={props.renderGainDb}
                onChangeGainDb={(renderGainDb) =>
                    props.onChangeGainsDb({ renderGainDb, micGainDb: props.micGainDb })
                }
            />
            <LedMeter
                icon={<IconMicrophone className="h-5 w-5" />}
                label="Microphone"
                accentClassName="text-fuchsia-400"
                variant="mic"
                sample={props.micSample}
                isRecording={props.isRecording}
                warningLabel={props.micLow ? 'Low' : undefined}
                gainDb={props.micGainDb}
                onChangeGainDb={(micGainDb) =>
                    props.onChangeGainsDb({ renderGainDb: props.renderGainDb, micGainDb })
                }
                disabled={!props.showMic}
            />
        </div>
    );
}
