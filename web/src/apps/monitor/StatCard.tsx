import type { IconComponent } from "@/design/icons";
import type { ReactNode } from "react";
import { AppIcon, Card, Sparkline, type Tone } from "@/design";
import styles from "./Monitor.module.css";

type Props = {
  icon: IconComponent;
  tone: Tone;
  title: string;
  value: ReactNode;
  unit?: string;
  history: readonly number[];
  color: string;
  footer: ReactNode;
};

/** One live metric: big number, unit, a short history chart and a footnote. */
export function StatCard({ icon, tone, title, value, unit, history, color, footer }: Props) {
  return (
    <Card as="section" className={styles.stat} aria-label={title}>
      <header className={styles.statHead}>
        <AppIcon icon={icon} tone={tone} size={24} />
        <h3>{title}</h3>
      </header>
      <p className={styles.statValue}>
        <span className="tabular">{value}</span>
        {unit && <small>{unit}</small>}
      </p>
      <Sparkline series={[{ values: history, color }]} label={title} height={56} />
      <p className={styles.statFooter}>{footer}</p>
    </Card>
  );
}
