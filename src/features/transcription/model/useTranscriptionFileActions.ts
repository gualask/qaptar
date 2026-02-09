import { useCallback } from "react";

import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { transcriptionGetRunsDir } from "@/shared/api";

import { withFinalTxtExtension } from "./transcriptionTypes";

type SafeInvoke = <T>(label: string, fn: () => Promise<T>) => Promise<T | null>;

type Options = {
  safeInvoke: SafeInvoke;
  runStatePath: string | null;
  resumeRedoRunStatePath: string;
  setWavPath: (path: string | null) => void;
  syncRunStatePath: (path: string | null) => void;
};

export function useTranscriptionFileActions(opts: Options) {
  const { safeInvoke, runStatePath, resumeRedoRunStatePath, setWavPath, syncRunStatePath } = opts;

  const openPathSafely = useCallback(
    async (path: string) => {
      const trimmedPath = path.trim();
      if (!trimmedPath) return;
      await safeInvoke("opener.open_path", () => openPath(trimmedPath));
    },
    [safeInvoke],
  );

  const chooseWav = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Choose WAV to transcribe",
      filters: [{ name: "WAV", extensions: ["wav"] }],
    });
    if (typeof selected !== "string") return;
    setWavPath(selected);
  }, [setWavPath]);

  const chooseRunState = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Choose transcription run state",
      filters: [{ name: "Run state JSON", extensions: ["json"] }],
    });
    if (typeof selected !== "string") return;
    syncRunStatePath(selected);
  }, [syncRunStatePath]);

  const openRunState = useCallback(async () => {
    const runPath = resumeRedoRunStatePath.trim() || runStatePath?.trim() || "";
    await openPathSafely(runPath);
  }, [openPathSafely, resumeRedoRunStatePath, runStatePath]);

  const openFinalTxt = useCallback(async () => {
    const runPath = resumeRedoRunStatePath.trim() || runStatePath?.trim() || "";
    if (!runPath) return;
    await openPathSafely(withFinalTxtExtension(runPath));
  }, [openPathSafely, resumeRedoRunStatePath, runStatePath]);

  const openRunsDir = useCallback(async () => {
    const runsDirPath = await safeInvoke("transcription_get_runs_dir", transcriptionGetRunsDir);
    if (!runsDirPath) return;
    await openPathSafely(runsDirPath);
  }, [openPathSafely, safeInvoke]);

  return {
    chooseWav,
    chooseRunState,
    openRunState,
    openFinalTxt,
    openRunsDir,
  };
}
