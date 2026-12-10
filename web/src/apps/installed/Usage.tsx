import { appsApi } from "@/api/apps";
import { Card } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, formatPercent } from "@/lib/format";
import { useAsync } from "@/lib/useAsync";
import styles from "./Installed.module.css";

/** CPU and memory the app uses now; nothing until the first answer, so the page does not jump. */
export function Usage({ appId }: { appId: string }) {
  const usage = useAsync(`stats:${appId}`, () => appsApi.stats(appId));
  if (!usage.data) return null;
  return (
    <div className={`${styles.usage} enter`}>
      <Card variant="inset" padding="sm">
        <p className={styles.muted}>{t("installed.cpu")}</p>
        <p className={styles.stat}>{formatPercent(usage.data.cpuPercent, locale)}</p>
      </Card>
      <Card variant="inset" padding="sm">
        <p className={styles.muted}>{t("installed.memory")}</p>
        <p className={styles.stat}>{formatBytes(usage.data.memoryBytes, locale)}</p>
      </Card>
    </div>
  );
}
