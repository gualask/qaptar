export const METER_HISTORY_SECONDS = 30;
export const METER_HZ = 10; // backend emits every ~100ms
export const METER_MAX_POINTS = METER_HISTORY_SECONDS * METER_HZ;

export function normalizeDbfs(dbfs: number) {
    // Map [-60..0] dBFS to [0..1] for UI.
    const clamped = Math.max(-60, Math.min(0, dbfs));
    return (clamped + 60) / 60;
}
