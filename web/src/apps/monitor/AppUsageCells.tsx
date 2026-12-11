import { locale, type MessageKey, t } from "@/i18n";
import { formatBytes, formatPercent, formatRate } from "@/lib/format";
import type { AppColumn } from "./columns";
import type { AppUsageRow } from "./useAppsUsage";
import styles from "./Monitor.module.css";

/** Header text of each optional column of the Apps table. */
export const APP_COLUMN_LABEL: Record<AppColumn, MessageKey> = {
  cpu: "monitor.cpu",
  memory: "monitor.processes.memory",
  download: "monitor.col.download",
  upload: "monitor.col.upload",
  received: "monitor.col.received",
  sent: "monitor.col.sent",
};

/** A dash for a value that can't be shown, with the reason on hover. */
function Dash({ why }: { why?: string }) {
  return <span className={styles.muted} title={why}>—</span>;
}

/** The cell of `column` for one app. A stopped app shows dashes; so does traffic it can't tell apart. */
export function AppUsageCell({ row, column }: { row: AppUsageRow; column: AppColumn }) {
  const { usage, rate } = row;
  const running = usage.containers.length > 0;
  const network = usage.network;
  const hostNetwork = running && !network ? t("monitor.apps.hostNetwork") : undefined;
  let value: string | null = null;
  if (running) {
    if (column === "cpu") value = formatPercent(usage.cpuPercent, locale);
    else if (column === "memory") value = formatBytes(usage.memoryBytes, locale);
    else if (column === "download" && rate) value = formatRate(rate.down, locale);
    else if (column === "upload" && rate) value = formatRate(rate.up, locale);
    else if (column === "received" && network) value = formatBytes(network.rxBytes, locale);
    else if (column === "sent" && network) value = formatBytes(network.txBytes, locale);
  }
  return <td className={styles.num}>{value ?? <Dash why={hostNetwork} />}</td>;
}
