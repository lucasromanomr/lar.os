import { useId } from "react";
import { cx } from "../../lib/cx";
import { areaPath, lastPoint, smoothPath } from "./path";
import styles from "./Sparkline.module.css";

export type SparklineSeries = { values: readonly number[]; color: string };

export type SparklineProps = {
  series: SparklineSeries[];
  /** Accessible summary of what the chart shows ("Download 1.2 MB/s"). */
  label: string;
  height?: number;
  /** Soft gradient under each line (default) or bare lines. */
  fill?: boolean;
  className?: string;
};

const WIDTH = 200;

/**
 * Small live chart (network, CPU history): smooth lines over a soft gradient, faint guides and
 * a glowing dot on the newest reading. Scales to the largest value; new readings glide in.
 */
export function Sparkline({ series, label, height = 48, fill = true, className }: SparklineProps) {
  const id = useId();
  const max = Math.max(1, ...series.flatMap((s) => s.values)) * 1.12; // headroom so peaks breathe
  const h = height - 3;
  return (
    <div className={cx(styles.chart, className)} style={{ height }} role="img" aria-label={label}>
      <svg className={styles.svg} viewBox={`0 0 ${WIDTH} ${height}`} preserveAspectRatio="none" aria-hidden="true">
        <defs>
          {series.map((s, i) => (
            <linearGradient key={s.color} id={`${id}-${i}`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={s.color} stopOpacity="0.32" />
              <stop offset="100%" stopColor={s.color} stopOpacity="0" />
            </linearGradient>
          ))}
        </defs>
        <line className={styles.guide} x1="0" x2={WIDTH} y1={h / 3} y2={h / 3} />
        <line className={styles.guide} x1="0" x2={WIDTH} y1={(2 * h) / 3} y2={(2 * h) / 3} />
        {fill && series.map((s, i) => <path key={`a${s.color}`} className={styles.area} d={areaPath(s.values, WIDTH, h, max)} fill={`url(#${id}-${i})`} />)}
        {series.map((s) => <path key={s.color} className={styles.line} d={smoothPath(s.values, WIDTH, h, max)} stroke={s.color} color={s.color} />)}
      </svg>
      {/* The dot is HTML so it stays round while the chart stretches. */}
      {series.map((s) => {
        const p = lastPoint(s.values, WIDTH, h, max);
        return p && <span key={`d${s.color}`} className={styles.dot} style={{ left: `${(p.x / WIDTH) * 100}%`, top: `${(p.y / height) * 100}%`, color: s.color }} />;
      })}
    </div>
  );
}
