import type { IconComponent } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { StatCard } from "./StatCard";

type Props = {
  icon: IconComponent;
  /** LarOS's share of the machine per stored bucket, oldest first. */
  cpu: readonly number[];
  /** LarOS's resident memory per stored bucket. */
  memory: readonly number[];
};

/** What LarOS itself costs the server: its latest CPU share, memory and recent CPU line. */
export function LarCard({ icon, cpu, memory }: Props) {
  const now = cpu.at(-1);
  const mem = memory.at(-1);
  return (
    <StatCard icon={icon} tone="graphite" title={t("monitor.lar")} value={now === undefined ? "—" : now.toLocaleString(locale, { maximumFractionDigits: 1 })}
      unit={t("monitor.lar.cpu")} history={cpu} color="var(--orange)"
      footer={mem === undefined ? t("monitor.lar.waiting") : t("monitor.lar.memory", { memory: formatBytes(mem, locale) })} />
  );
}
