import { useState } from "react";
import { Badge, PageHeader, Panel, Segmented, Spinner } from "@/design";
import { t } from "@/i18n";
import { useMetrics } from "@/shell/common/useMetrics";
import { Disks } from "./Disks";
import { healthOf } from "./health";
import { Overview } from "./Overview";
import { Processes } from "./Processes";
import styles from "./Monitor.module.css";

type Tab = "overview" | "processes" | "disks";

const BADGE = { ok: "success", warning: "warning", critical: "danger" } as const;

/** Activity monitor: a plain-language health line, live charts, processes and disks. */
export function Monitor() {
  const metrics = useMetrics();
  const [tab, setTab] = useState<Tab>("overview");
  const health = metrics ? healthOf(metrics) : null;
  return (
    <Panel>
      <PageHeader
        title={health ? t(health.key) : t("common.loading")}
        subtitle={health && <Badge tone={BADGE[health.level]} dot>{t(`monitor.level.${health.level}`)}</Badge>}
        actions={
          <Segmented
            label={t("apps.monitor")}
            value={tab}
            onChange={setTab}
            options={[
              { value: "overview", label: t("monitor.tab.overview") },
              { value: "processes", label: t("monitor.processes") },
              { value: "disks", label: t("monitor.disks") },
            ]}
          />
        }
      />
      {!metrics ? (
        <Spinner label={t("common.loading")} className={styles.spinner} />
      ) : tab === "overview" ? (
        <Overview metrics={metrics} />
      ) : tab === "processes" ? (
        <Processes />
      ) : (
        <Disks disks={metrics.disks} />
      )}
    </Panel>
  );
}
