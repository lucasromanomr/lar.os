import { CheckCircle2 } from "@/design/icons";
import type { CleanupReportDto } from "@/api/generated/CleanupReportDto";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import styles from "./Docker.module.css";

/** What the last cleanup did: the space freed, how many items went and any refusals. */
export function CleanupResult({ report }: { report: CleanupReportDto }) {
  const count = report.removed.length;
  return (
    <section className={`${styles.result} sq enter`} role="status">
      <CheckCircle2 size={28} className={styles.resultIcon} />
      <div>
        <p className={styles.resultTitle}>{t("settings.docker.done", { size: formatBytes(report.freedBytes, locale) })}</p>
        <p className={styles.resultDetail}>{t(count === 1 ? "settings.docker.doneOne" : "settings.docker.doneMany", { count })}</p>
        {report.failed.length > 0 && (
          <p className={styles.resultFailed}>{t("settings.docker.failed", { count: report.failed.length })}</p>
        )}
      </div>
    </section>
  );
}
