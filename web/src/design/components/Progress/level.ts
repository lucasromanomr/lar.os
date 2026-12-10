export type UsageLevel = "normal" | "warning" | "critical";

/** Colour band of a usage percentage: amber from 80 %, red from 90 %. */
export function usageLevel(percent: number): UsageLevel {
  if (percent >= 90) return "critical";
  if (percent >= 80) return "warning";
  return "normal";
}

/** Clamps to 0–100 and turns NaN into 0, so a bad reading never breaks the drawing. */
export function clampPercent(percent: number): number {
  return Number.isFinite(percent) ? Math.min(100, Math.max(0, percent)) : 0;
}
