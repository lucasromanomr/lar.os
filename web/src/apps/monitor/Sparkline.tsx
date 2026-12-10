import { useId } from "react";

/** Area chart of recent samples, scaled to `max` (or the largest sample). */
export function Sparkline({ values, max, tone = "accent", label }: { values: number[]; max?: number; tone?: string; label: string }) {
  const id = `s${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const W = 240;
  const H = 64;
  const top = Math.max(max ?? 0, ...values, 1e-9);
  const n = Math.max(values.length, 2);
  const points = values.map((v, i) => [(i / (n - 1)) * W, H - (Math.min(v, top) / top) * (H - 4) - 2] as const);
  const line = points.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join("");
  const last = points.at(-1);
  return (
    <svg className={`sparkline tone-${tone}`} viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={label}>
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="currentColor" stopOpacity="0.35" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0" />
        </linearGradient>
      </defs>
      {[0.25, 0.5, 0.75].map((f) => (
        <path key={f} d={`M0 ${H * f}H${W}`} className="sparkline-grid" />
      ))}
      {points.length > 1 && last && (
        <>
          <path d={`${line}L${last[0].toFixed(1)} ${H}L0 ${H}Z`} fill={`url(#${id})`} />
          <path d={line} fill="none" stroke="currentColor" strokeWidth="1.6" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
        </>
      )}
    </svg>
  );
}
