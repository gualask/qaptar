import { useCallback, useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";

import type { AppSettings, AudioProfileId, CaptureMode, MicModeId } from "@/types";
import { isAudioProfileId, isMicModeId } from "@/types";
import { useSettingsPersistence } from "./useSettingsPersistence";

export function usePersistedSettings(appendUiError: (message: string) => void) {
  const persistence = useSettingsPersistence(appendUiError);
  const {
    get,
    reset: persistReset,
    setProfile: persistProfile,
    setMicMode: persistMicMode,
    setCaptureMode: persistCaptureMode,
    setOutputDir: persistOutputDir,
    setGainsDb: persistGainsDb,
    setRenderDeviceId: persistRenderDeviceId,
    setTranscriptionDefaults: persistTranscriptionDefaults,
  } = persistence;

  const [profile, setProfile] = useState<AudioProfileId>("speech");
  const [micMode, setMicMode] = useState<MicModeId>("off");
  const [outputDir, setOutputDir] = useState<string>("");
  const [captureMode, setCaptureMode] = useState<CaptureMode>({ type: "SystemMix" });
  const [renderGainDb, setRenderGainDb] = useState<number>(0);
  const [micGainDb, setMicGainDb] = useState<number>(0);
  const [renderDeviceId, setRenderDeviceId] = useState<string | null>(null);
  const [transcriptionModelRepoId, setTranscriptionModelRepoId] = useState<string>(
    "onnx-community/whisper-tiny-ONNX",
  );
  const [transcriptionModelRevision, setTranscriptionModelRevision] = useState<string>("");
  const [transcriptionLanguage, setTranscriptionLanguage] = useState<string>("");
  const [transcriptionReturnTimestamps, setTranscriptionReturnTimestamps] = useState<boolean>(false);

  const applySettings = useCallback((settings: AppSettings) => {
    if (isAudioProfileId(settings.profile)) {
      setProfile(settings.profile);
    }
    if (isMicModeId(settings.mic_mode)) {
      setMicMode(settings.mic_mode);
    }
    setOutputDir(settings.output_dir ?? "");
    setCaptureMode(settings.capture_mode ?? { type: "SystemMix" });
    setRenderGainDb(typeof settings.render_gain_db === "number" ? settings.render_gain_db : 0);
    setMicGainDb(typeof settings.mic_gain_db === "number" ? settings.mic_gain_db : 0);
    setRenderDeviceId(
      typeof settings.render_device_id === "string" ? settings.render_device_id : null,
    );

    const td = settings.transcription_defaults;
    if (td && typeof td.model_repo_id === "string" && td.model_repo_id.trim()) {
      setTranscriptionModelRepoId(td.model_repo_id);
    }
    setTranscriptionModelRevision(typeof td?.model_revision === "string" ? td.model_revision : "");
    setTranscriptionLanguage(typeof td?.language === "string" ? td.language : "");
    setTranscriptionReturnTimestamps(!!td?.return_timestamps);
  }, []);

  const reloadSettings = useCallback(async () => {
    const settings = await get();
    if (!settings) return;
    applySettings(settings);
  }, [applySettings, get]);

  useEffect(() => {
    void reloadSettings();
  }, [reloadSettings]);

  const setPersistedProfile = useCallback(
    async (next: AudioProfileId) => {
      setProfile(next);
      await persistProfile(next);
    },
    [persistProfile],
  );

  const setPersistedMicMode = useCallback(
    async (next: MicModeId) => {
      setMicMode(next);
      await persistMicMode(next);
    },
    [persistMicMode],
  );

  const setPersistedCaptureMode = useCallback(
    async (next: CaptureMode) => {
      setCaptureMode(next);
      await persistCaptureMode(next);
    },
    [persistCaptureMode],
  );

  const chooseOutputDir = useCallback(async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Choose output directory",
    });
    if (typeof selected !== "string") return;

    setOutputDir(selected);
    await persistOutputDir(selected);
  }, [persistOutputDir]);

  const clearOutputDir = useCallback(async () => {
    setOutputDir("");
    await persistOutputDir(null);
  }, [persistOutputDir]);

  const setPersistedGainsDb = useCallback(
    async (next: { renderGainDb: number; micGainDb: number }) => {
      setRenderGainDb(next.renderGainDb);
      setMicGainDb(next.micGainDb);
      await persistGainsDb(next);
    },
    [persistGainsDb],
  );

  const setPersistedRenderDeviceId = useCallback(
    async (next: string | null) => {
      setRenderDeviceId(next);
      await persistRenderDeviceId(next);
    },
    [persistRenderDeviceId],
  );

  const setPersistedTranscriptionDefaults = useCallback(
    async (next: {
      modelRepoId: string;
      modelRevision: string;
      language: string;
      returnTimestamps: boolean;
    }) => {
      setTranscriptionModelRepoId(next.modelRepoId);
      setTranscriptionModelRevision(next.modelRevision);
      setTranscriptionLanguage(next.language);
      setTranscriptionReturnTimestamps(next.returnTimestamps);
      await persistTranscriptionDefaults({
        model_repo_id: next.modelRepoId,
        model_revision: next.modelRevision.trim() ? next.modelRevision : null,
        language: next.language.trim() ? next.language : null,
        return_timestamps: next.returnTimestamps,
      });
    },
    [persistTranscriptionDefaults],
  );

  const resetPersistedSettings = useCallback(async () => {
    const settings = await persistReset();
    if (!settings) return false;
    applySettings(settings);
    return true;
  }, [applySettings, persistReset]);

  return {
    profile,
    micMode,
    outputDir,
    captureMode,
    renderGainDb,
    micGainDb,
    renderDeviceId,
    transcriptionDefaults: {
      modelRepoId: transcriptionModelRepoId,
      modelRevision: transcriptionModelRevision,
      language: transcriptionLanguage,
      returnTimestamps: transcriptionReturnTimestamps,
    },
    setPersistedProfile,
    setPersistedMicMode,
    setPersistedCaptureMode,
    chooseOutputDir,
    clearOutputDir,
    setPersistedGainsDb,
    setPersistedRenderDeviceId,
    setPersistedTranscriptionDefaults,
    resetPersistedSettings,
    reloadSettings,
  };
}
