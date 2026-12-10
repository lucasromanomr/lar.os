import { sparklinePath } from "./path";
import styles from "./Sparkline.module.css";

export type SparklineSeries = { values: readonly number[]; color: string };

export type SparklineProps = {
  series: SparklineSeries[];
  /** Accessible summary of what the chart shows ("Download 1.2 MB/s"). */
  label: string;
  height?: number;
  className?: string;
};

/** Small line chart for live values (network, CPU history). Scales to the largest value. */
export function Sparkline({ series, label, height = 48, className }: SparklineProps) {
  const width = 200;
  const max = Math.max(1, ...series.flatMap((s) => s.values));
  return (
    <svg className={`${styles.sparkline} ${className ?? ""}`} viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" role="img" aria-label={label} style={{ height }}>
      {series.map((s) => (
        <path key={s.color} d={sparklinePath(s.values, width, height - 2, max)} stroke={s.color} className={styles.line} />
      ))}
    </svg>
  );
}
