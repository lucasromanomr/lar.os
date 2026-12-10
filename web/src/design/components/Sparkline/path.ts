type Point = { x: number; y: number };

function points(values: readonly number[], w: number, h: number, max: number): Point[] {
  const top = max > 0 ? max : 1;
  const step = w / (values.length - 1);
  return values.map((v, i) => ({ x: i * step, y: h - (Math.min(Math.max(v, 0), top) / top) * h }));
}

const f = (n: number) => n.toFixed(1);

/**
 * SVG path of a line chart through `values`, scaled so `max` touches the top of a w×h box.
 * Points are spread evenly; with fewer than two values the path is empty.
 */
export function sparklinePath(values: readonly number[], w: number, h: number, max: number): string {
  if (values.length < 2) return "";
  return points(values, w, h, max)
    .map((p, i) => `${i === 0 ? "M" : "L"}${f(p.x)} ${f(p.y)}`)
    .join(" ");
}

/**
 * The same line drawn as a smooth curve: each segment is a cubic whose handles sit halfway
 * across it at the heights of its two ends, so the curve never overshoots a reading.
 */
export function smoothPath(values: readonly number[], w: number, h: number, max: number): string {
  if (values.length < 2) return "";
  const pts = points(values, w, h, max);
  return pts
    .map((p, i) => {
      const prev = pts[i - 1];
      if (!prev) return `M${f(p.x)} ${f(p.y)}`;
      const mid = (prev.x + p.x) / 2;
      return `C${f(mid)} ${f(prev.y)} ${f(mid)} ${f(p.y)} ${f(p.x)} ${f(p.y)}`;
    })
    .join(" ");
}

/** A smooth line closed down to the bottom edge, for the soft fill under it. */
export function areaPath(values: readonly number[], w: number, h: number, max: number): string {
  const line = smoothPath(values, w, h, max);
  return line ? `${line} L${f(w)} ${f(h)} L0.0 ${f(h)} Z` : "";
}

/** Where the newest reading sits, for the live dot; null with no readings. */
export function lastPoint(values: readonly number[], w: number, h: number, max: number): Point | null {
  if (values.length === 0) return null;
  if (values.length === 1) return points([values[0] ?? 0, values[0] ?? 0], w, h, max)[1] ?? null;
  return points(values, w, h, max).at(-1) ?? null;
}
