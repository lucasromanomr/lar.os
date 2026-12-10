import { Power } from "@/design/icons";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { locale, t } from "@/i18n";
import { formatUptimeShort } from "@/lib/uptime";
import { useNow } from "../../common/useNow";
import { Widget } from "./Widget";
import styles from "./Widgets.module.css";

const since = new Intl.DateTimeFormat(locale, { weekday: "long", hour: "2-digit", minute: "2-digit" });

/** How long the server has been on, and since when. */
export function UptimeWidget({ summary }: { summary: SystemSummaryDto | null }) {
  const now = useNow();
  const bootedAt = summary ? new Date(now.getTime() - summary.uptimeSeconds * 1000) : null;
  return (
    <Widget icon={Power} tone="green" title={t("widgets.uptime")}>
      <p className={styles.bigNumber}>{summary ? formatUptimeShort(summary.uptimeSeconds) : "—"}</p>
      <p className={styles.footnote}>{bootedAt ? t("widgets.since", { when: since.format(bootedAt) }) : ""}</p>
    </Widget>
  );
}
