import { t } from "@/i18n";
import { useMetrics } from "../common/useMetrics";
import { NetworkWidget } from "../desktop/widgets/NetworkWidget";
import { StorageWidget } from "../desktop/widgets/StorageWidget";
import { SystemWidget } from "../desktop/widgets/SystemWidget";
import styles from "./Handheld.module.css";

/** The desktop widgets as separate blocks under the server card: storage and system side by side, network across. */
export function HomeWidgets() {
  const metrics = useMetrics();
  return (
    <div className={styles.widgets} role="group" aria-label={t("shell.widgets")}>
      <StorageWidget metrics={metrics} />
      <SystemWidget metrics={metrics} />
      <div className={styles.wideWidget}>
        <NetworkWidget metrics={metrics} />
      </div>
    </div>
  );
}
