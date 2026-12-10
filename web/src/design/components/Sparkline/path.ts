/**
 * SVG path of a line chart through `values`, scaled so `max` touches the top of a w×h box.
 * Points are spread evenly; with fewer than two values the path is empty.
 */
export function sparklinePath(values: readonly number[], w: number, h: number, max: number): string {
  if (values.length < 2) return "";
  const top = max > 0 ? max : 1;
  const step = w / (values.length - 1);
  return values
    .map((v, i) => {
      const y = h - (Math.min(Math.max(v, 0), top) / top) * h;
      return `${i === 0 ? "M" : "L"}${(i * step).toFixed(1)} ${y.toFixed(1)}`;
    })
    .join(" ");
}
