import { cx } from "../../lib/cx";
import styles from "./BarChart.module.css";
import { barPercents, showsLabel } from "./scale";

export type BarDatum = {
  /** Short axis label ("14", "Mon", "Dec"). */
  label: string;
  value: number;
  /** Long name for the tooltip and screen readers ("Monday, 7 December"); defaults to `label`. */
  description?: string;
};

export type BarChartProps = {
  data: readonly BarDatum[];
  /** Accessible name of the whole chart ("Energy this week"). */
  label: string;
  /** Formats a value for tooltips and screen readers ("0.15 kWh"). */
  formatValue: (value: number) => string;
  /** Plot height in pixels, without the axis. */
  height?: number;
  /** Paints the last bar in the accent colour and the others softer (the period in progress). */
  highlightLast?: boolean;
  className?: string;
};

/**
 * Small column chart for a series over time (energy per hour, day or month). Bars scale to the
 * tallest one. Every bar is a list item with its label and value for screen readers, and shows a
 * tooltip on hover or keyboard focus. Axis labels thin out when there are many bars.
 */
export function BarChart({ data, label, formatValue, height = 140, highlightLast, className }: BarChartProps) {
  const percents = barPercents(data.map((d) => d.value));
  return (
    <figure className={cx(styles.chart, className)} aria-label={label}>
      <ol className={styles.bars} style={{ height }}>
        {data.map((d, i) => {
          const text = `${d.description ?? d.label}: ${formatValue(d.value)}`;
          return (
            // The tooltip needs focus to show for keyboard users.
            // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
            <li key={`${d.label}-${d.description ?? i}`} className={styles.column} tabIndex={0}
              data-current={highlightLast && i === data.length - 1 ? "" : undefined}>
              <span className={styles.bar} style={{ height: `${percents[i] ?? 0}%` }} />
              <span className="sr-only">{text}</span>
              <span className={styles.tip} aria-hidden="true">{text}</span>
            </li>
          );
        })}
      </ol>
      <div className={styles.axis} aria-hidden="true">
        {data.map((d, i) => (
          <span key={`${d.label}-${d.description ?? i}`}>{showsLabel(i, data.length) ? d.label : ""}</span>
        ))}
      </div>
    </figure>
  );
}
