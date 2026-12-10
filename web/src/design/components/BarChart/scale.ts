/** Height of each bar as a percentage of the tallest one; all zero when nothing is above zero. */
export function barPercents(values: readonly number[]): number[] {
  const max = Math.max(0, ...values.filter(Number.isFinite));
  return values.map((v) => (max > 0 && Number.isFinite(v) ? Math.max(0, (v / max) * 100) : 0));
}

/**
 * Show one axis label every `n` bars so labels never crowd: all of them up to 12 bars, then a
 * step that keeps about six labels (24 hours → every 4th, 30 days → every 5th).
 */
export function labelStep(count: number): number {
  return count <= 12 ? 1 : Math.ceil(count / 6);
}

/** Whether bar `index` carries a visible axis label: counted back from the last (newest) bar. */
export function showsLabel(index: number, count: number): boolean {
  return (count - 1 - index) % labelStep(count) === 0;
}
