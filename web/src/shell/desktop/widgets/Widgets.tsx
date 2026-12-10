import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { t } from "@/i18n";
import { useMetrics } from "../../common/useMetrics";
import { NetworkWidget } from "./NetworkWidget";
import { StorageWidget } from "./StorageWidget";
import { SystemWidget } from "./SystemWidget";
import { UptimeWidget } from "./UptimeWidget";
import styles from "./Widgets.module.css";

/** Column of glass widgets on the right of the desktop, under the windows. */
export function Widgets({ summary }: { summary: SystemSummaryDto | null }) {
  const metrics = useMetrics();
  return (
    <aside className={styles.column} aria-label={t("shell.widgets")}>
      <StorageWidget metrics={metrics} />
      <SystemWidget metrics={metrics} />
      <NetworkWidget metrics={metrics} />
      <UptimeWidget summary={summary} />
    </aside>
  );
}
