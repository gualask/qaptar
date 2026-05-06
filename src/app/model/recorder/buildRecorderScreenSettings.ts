import type { RecorderScreenSettings } from '@/features/recorder/ui/RecorderScreen';
import type { OutputDirModel, RecorderSettingsModel } from './types';

export function buildRecorderScreenSettings(params: {
    isWindows: boolean;
    settings: RecorderSettingsModel;
    outputDir: OutputDirModel;
    debugLogEnabled: boolean;
}): RecorderScreenSettings {
    const { isWindows, settings, outputDir, debugLogEnabled } = params;
    return {
        isWindows,
        profile: settings.profile,
        micMode: settings.micMode,
        renderGainDb: settings.renderGainDb,
        micGainDb: settings.micGainDb,
        renderDeviceId: settings.renderDeviceId,
        captureMode: settings.captureMode,
        outputDir: settings.outputDir,
        effectiveOutputDir: outputDir.effectiveOutputDir,
        outputDirResolveError: outputDir.resolveError,
        debugLogEnabled,
    };
}
