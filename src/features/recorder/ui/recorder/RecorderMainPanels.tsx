import type {
    RecorderScreenActions,
    RecorderScreenData,
    RecorderScreenSettings,
} from '@/features/recorder/ui/RecorderScreen';
import { LevelsRow } from '@/features/recorder/ui/recording/LevelsRow';
import { VerticalMeters } from '@/features/recorder/ui/recording/VerticalMeters';
import { LogsPanel } from '@/shared/ui/LogsPanel';
import { Panel } from '@/shared/ui/Panel';

export function RecorderMainPanels(props: {
    settings: RecorderScreenSettings;
    data: RecorderScreenData;
    actions: RecorderScreenActions;
}) {
    const isRecording = props.data.recordingState?.type === 'Recording';

    return (
        <section className="flex-1 min-h-0 px-5 pb-5 flex flex-col gap-3 overflow-hidden">
            <div className="grid grid-cols-12 grid-rows-1 gap-3 flex-1 min-h-0 items-stretch">
                <Panel
                    variant="deep"
                    className="col-span-8 p-4 relative flex flex-col min-h-0 h-full"
                >
                    {isRecording ? (
                        <div className="absolute top-4 right-4 z-10 px-3 py-1.5 bg-black/40 border border-white/10 rounded-2xl pointer-events-none">
                            <span className="text-xs font-mono text-emerald-300 font-bold">
                                REC ● LIVE
                            </span>
                        </div>
                    ) : null}

                    <div className="flex-1 min-h-0">
                        <LevelsRow
                            isRecording={isRecording}
                            micMode={props.settings.micMode}
                            historyRef={props.data.meterHistoryRef}
                            historyVersion={props.data.meterHistoryVersion}
                        />
                    </div>
                </Panel>

                <div className="col-span-4 flex flex-col gap-3 min-h-0 h-full">
                    <Panel className="p-3 flex-1 min-h-0 h-full">
                        <VerticalMeters
                            outputSample={props.data.outputMeterSample}
                            micSample={props.data.micMeterSample}
                            showMic={props.settings.micMode !== 'off'}
                            renderGainDb={props.settings.renderGainDb}
                            micGainDb={props.settings.micGainDb}
                            onChangeGainsDb={props.actions.onChangeGainsDb}
                            micLow={props.data.micLow}
                        />
                    </Panel>
                </div>
            </div>

            <LogsPanel
                title="System trace"
                logs={props.data.logs}
                onClear={props.actions.onClearLogs}
                collapsible
                defaultCollapsed={false}
            />
        </section>
    );
}
