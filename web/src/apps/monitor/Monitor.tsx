import { useState } from "react";
import { CloudOff } from "@/design/icons";
import { Badge, EmptyState, LoadingView, PageHeader, Panel, Segmented } from "@/design";
import { t } from "@/i18n";
import { useMetrics, useMetricsFailing } from "@/shell/common/useMetrics";
import { AppsUsage } from "./AppsUsage";
import { Disks } from "./Disks";
import { healthOf } from "./health";
import { Overview } from "./Overview";
import { Processes } from "./Processes";
import { ServerHealth } from "./ServerHealth";
import styles from "./Monitor.module.css";

type Tab = "overview" | "apps" | "processes" | "disks";

const BADGE = { ok: "success", warning: "warning", critical: "danger" } as const;

/** Activity monitor: a plain-language health line, live charts, apps, processes and disks. */
export function Monitor() {
  const metrics = useMetrics();
  // Polling keeps retrying; meanwhile say the numbers are missing or old instead of looking live.
  const failing = useMetricsFailing();
  const [tab, setTab] = useState<Tab>("overview");
  const health = metrics ? healthOf(metrics) : null;
  return (
    <Panel>
      <PageHeader
        title={health ? t(health.key) : t(failing ? "monitor.unreachable" : "common.loading")}
        subtitle={
          failing && health ? (
            <Badge tone="warning" dot>{t("monitor.stale")}</Badge>
          ) : (
            health && <Badge tone={BADGE[health.level]} dot>{t(`monitor.level.${health.level}`)}</Badge>
          )
        }
        actions={
          <Segmented
            className={styles.tabs}
            label={t("apps.monitor")}
            value={tab}
            onChange={setTab}
            options={[
              { value: "overview", label: t("monitor.tab.overview") },
              { value: "apps", label: t("monitor.tab.apps") },
              { value: "processes", label: t("monitor.processes") },
              { value: "disks", label: t("monitor.disks") },
            ]}
          />
        }
      />
      {tab === "overview" && <ServerHealth disks={failing ? undefined : metrics?.disks} loadingStorage={!metrics && !failing} />}
      {!metrics && failing ? (
        <EmptyState icon={CloudOff} title={t("monitor.unreachable")} description={t("monitor.retrying")} />
      ) : !metrics ? (
        <LoadingView label={t("common.loading")} />
      ) : tab === "overview" ? (
        <Overview metrics={metrics} />
      ) : tab === "apps" ? (
        <AppsUsage />
      ) : tab === "processes" ? (
        <Processes />
      ) : (
        <Disks disks={metrics.disks} />
      )}
    </Panel>
  );
}
