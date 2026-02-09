import { useCallback, useEffect, useRef, useState } from "react";

import {
  DEFAULT_MODEL_REPO_ID,
  type TranscriptionConfigDraft,
  type TranscriptionDefaults,
} from "./transcriptionTypes";

type Options = {
  defaults: TranscriptionDefaults;
  persistDefaults: (next: TranscriptionDefaults) => Promise<void>;
};

export function useTranscriptionDraft(opts: Options) {
  const [draft, setDraft] = useState<TranscriptionConfigDraft>({
    wavPath: null,
    modelRepoId: opts.defaults.modelRepoId || DEFAULT_MODEL_REPO_ID,
    modelRevision: opts.defaults.modelRevision,
    language: opts.defaults.language,
    returnTimestamps: opts.defaults.returnTimestamps,
  });

  const userTouchedDefaultsRef = useRef(false);
  const lastAppliedDefaultsRef = useRef(opts.defaults);

  useEffect(() => {
    const prev = lastAppliedDefaultsRef.current;
    const next = opts.defaults;
    lastAppliedDefaultsRef.current = next;

    if (userTouchedDefaultsRef.current) return;
    if (
      prev.modelRepoId !== next.modelRepoId ||
      prev.modelRevision !== next.modelRevision ||
      prev.language !== next.language ||
      prev.returnTimestamps !== next.returnTimestamps
    ) {
      setDraft((current) => ({
        ...current,
        modelRepoId: next.modelRepoId || DEFAULT_MODEL_REPO_ID,
        modelRevision: next.modelRevision,
        language: next.language,
        returnTimestamps: next.returnTimestamps,
      }));
    }
  }, [opts.defaults]);

  useEffect(() => {
    if (!userTouchedDefaultsRef.current) return;

    const timeout = setTimeout(() => {
      void opts.persistDefaults({
        modelRepoId: draft.modelRepoId,
        modelRevision: draft.modelRevision,
        language: draft.language,
        returnTimestamps: draft.returnTimestamps,
      });
    }, 400);

    return () => clearTimeout(timeout);
  }, [draft.language, draft.modelRepoId, draft.modelRevision, draft.returnTimestamps, opts.persistDefaults]);

  const setWavPath = useCallback((wavPath: string | null) => {
    setDraft((current) => ({ ...current, wavPath }));
  }, []);

  const setModelRepoId = useCallback((modelRepoId: string) => {
    userTouchedDefaultsRef.current = true;
    setDraft((current) => ({ ...current, modelRepoId }));
  }, []);

  const setModelRevision = useCallback((modelRevision: string) => {
    userTouchedDefaultsRef.current = true;
    setDraft((current) => ({ ...current, modelRevision }));
  }, []);

  const setLanguage = useCallback((language: string) => {
    userTouchedDefaultsRef.current = true;
    setDraft((current) => ({ ...current, language }));
  }, []);

  const setReturnTimestamps = useCallback((returnTimestamps: boolean) => {
    userTouchedDefaultsRef.current = true;
    setDraft((current) => ({ ...current, returnTimestamps }));
  }, []);

  return {
    draft,
    setWavPath,
    setModelRepoId,
    setModelRevision,
    setLanguage,
    setReturnTimestamps,
  };
}
