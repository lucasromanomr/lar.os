import { Power } from "@/design/icons";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { locale, t } from "@/i18n";
import { splitDuration } from "@/lib/format";
import { useNow } from "../../common/useNow";
import { Widget } from "./Widget";
import styles from "./Widgets.module.css";

/** The unit alone ("d", "h", "min") from a "{n} d" message, so the number can be drawn bigger. */
const unit = (key: "duration.days" | "duration.hours" | "duration.minutes") => t(key, { n: "" }).trim();

const since = new Intl.DateTimeFormat(locale, { weekday: "long", hour: "2-digit", minute: "2-digit" });

/** How long the server has been on, as big days and hours, and since when. */
export function UptimeWidget({ summary }: { summary: SystemSummaryDto | null }) {
  const now = useNow();
  const bootedAt = summary ? new Date(now.getTime() - summary.uptimeSeconds * 1000) : null;
  const parts = summary ? splitDuration(summary.uptimeSeconds) : null;
  const units = parts
    ? parts.days > 0
      ? [[parts.days, unit("duration.days")], [parts.hours, unit("duration.hours")]]
      : [[parts.hours, unit("duration.hours")], [parts.minutes, unit("duration.minutes")]]
    : [];
  return (
    <Widget icon={Power} tone="green" title={t("widgets.uptime")}>
      <p className={styles.bigNumber}>
        {parts
          ? units.map(([n, suffix]) => (
              <span key={suffix} className={styles.unitPair}>
                {n}
                <small>{suffix}</small>
              </span>
            ))
          : "—"}
      </p>
      <p className={styles.footnote}>{bootedAt ? t("widgets.since", { when: since.format(bootedAt) }) : ""}</p>
    </Widget>
  );
}
