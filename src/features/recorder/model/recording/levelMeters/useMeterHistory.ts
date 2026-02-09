import { useCallback, useRef } from "react";

import type { LevelMeterSource } from "@/types";
import { METER_MAX_POINTS, normalizeDbfs } from "@/shared/meter";

export type MeterHistory = { output: number[]; mic: number[] };

export function useMeterHistory() {
  const historyRef = useRef<MeterHistory>({ output: [], mic: [] });

  const push = useCallback((source: LevelMeterSource, dbfs: number) => {
    const key = source === "mic" ? "mic" : "output";
    const arr = historyRef.current[key];
    arr.push(normalizeDbfs(dbfs));
    if (arr.length > METER_MAX_POINTS) arr.shift();
  }, []);

  const reset = useCallback(() => {
    historyRef.current.output = [];
    historyRef.current.mic = [];
  }, []);

  return { historyRef, push, reset };
}

