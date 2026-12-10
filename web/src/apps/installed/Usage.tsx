import { appsApi, type AppUsageDto } from "@/api/apps";
import { ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, formatPercent } from "@/lib/format";
import { useAsync } from "@/lib/useAsync";
import styles from "./Usage.module.css";

/** CPU and memory the app uses now; nothing until the first answer, so the page does not jump. */
export function Usage({ appId }: { appId: string }) {
  const usage = useAsync(`stats:${appId}`, () => appsApi.stats(appId));
  if (!usage.data) return null;
  const { cpuPercent, memoryBytes } = usage.data;
  const limit = memoryLimit(usage.data);
  return (
    <div className={`${styles.usage} enter`}>
      <Meter label={t("installed.cpu")} value={formatPercent(cpuPercent, locale)} note={t("installed.cpuOfCore")} percent={cpuPercent} />
      <Meter
        label={t("installed.memory")}
        value={formatBytes(memoryBytes, locale)}
        note={limit ? t("installed.memoryOf", { limit: formatBytes(limit, locale) }) : ""}
        percent={limit ? (memoryBytes / limit) * 100 : null}
      />
    </div>
  );
}

/** The memory the app may use in all: the sum of its containers' limits, or null when none has one. */
export function memoryLimit(usage: AppUsageDto): number | null {
  const total = usage.containers.reduce((sum, c) => sum + Math.max(0, c.memoryLimitBytes), 0);
  return total > 0 ? total : null;
}

function Meter({ label, value, note, percent }: { label: string; value: string; note: string; percent: number | null }) {
  return (
    <div className={`${styles.meter} sq`}>
      <p className={styles.head}>
        <span className={styles.label}>{label}</span>
        {note && <span className={styles.note}>{note}</span>}
      </p>
      <p className={styles.value}>{value}</p>
      {percent !== null && <ProgressBar percent={percent} label={label} className={styles.bar} />}
    </div>
  );
}
