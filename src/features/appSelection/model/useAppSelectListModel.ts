import { useCallback, useEffect, useMemo, useState } from "react";

import type { AppSelection } from "@/types";
import type { AppEntry } from "@/features/appSelection/appEntries";
import { basename, buildAppEntries } from "@/features/appSelection/appEntries";
import { useAppCandidates } from "./useAppCandidates";

export function useAppSelectListModel(props: {
  selectedApp: AppSelection | null;
  onChangeSelectedApp: (next: AppSelection | null) => void;
}) {
  const { selectedApp, onChangeSelectedApp } = props;

  const [onlyActiveAudio, setOnlyActiveAudio] = useState(true);
  const [query, setQuery] = useState("");

  const {
    processes,
    activeAudioPids,
    refreshProcesses,
    refreshActiveAudioPids,
  } = useAppCandidates();

  const refreshAll = useCallback(async () => {
    await refreshProcesses();
    if (onlyActiveAudio) await refreshActiveAudioPids();
  }, [onlyActiveAudio, refreshProcesses, refreshActiveAudioPids]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const appEntries = useMemo(() => buildAppEntries(processes), [processes]);
  const activeSet = useMemo(() => new Set(activeAudioPids), [activeAudioPids]);

  const normalizedQuery = query.trim().toLowerCase();
  const appsForList = useMemo(() => {
    let list = appEntries;
    if (onlyActiveAudio) {
      list = list.filter((a) => a.pids.some((pid) => activeSet.has(pid)));
    }
    if (!normalizedQuery) return list;
    return list.filter((a) => {
      const hay = `${a.display} ${a.name} ${a.exe_path ?? ""}`.toLowerCase();
      return hay.includes(normalizedQuery);
    });
  }, [activeSet, appEntries, normalizedQuery, onlyActiveAudio]);

  const selectedAppKey = selectedApp?.exe_path ?? selectedApp?.name ?? null;

  const selectedInFiltered =
    selectedAppKey != null &&
    appsForList.some((a) => (a.exe_path ?? a.name) === selectedAppKey);

  const selectedFallback: AppEntry[] =
    selectedAppKey != null && !selectedInFiltered
      ? [
          {
            key: `selected:${selectedAppKey}`,
            display: basename(selectedAppKey),
            exe_path: selectedApp?.exe_path ?? null,
            name: selectedApp?.name ?? "selected",
            pids: [],
          },
        ]
      : [];

  const appListItems = [...selectedFallback, ...appsForList].slice(0, 400);

  const clearSelection = useCallback(() => {
    onChangeSelectedApp(null);
  }, [onChangeSelectedApp]);

  const selectApp = useCallback(
    (a: AppEntry) => {
      onChangeSelectedApp({
        pid: null,
        name: a.name,
        exe_path: a.exe_path,
      });
    },
    [onChangeSelectedApp],
  );

  const changeOnlyActiveAudio = useCallback(
    (next: boolean) => {
      setOnlyActiveAudio(next);
      if (next) void refreshActiveAudioPids();
    },
    [refreshActiveAudioPids],
  );

  return {
    // state
    onlyActiveAudio,
    query,

    // data
    activeSet,
    appListItems,
    selectedAppKey,

    // actions
    changeOnlyActiveAudio,
    refreshAll,
    clearSelection,
    selectApp,
    setQuery,
  };
}
