import { useMemo, useState } from "react";
import { AppIcon, Card, EmptyState, Segmented, Spinner } from "@/design";
import { Boxes, CircleAlert, Container } from "@/design/icons";
import { t } from "@/i18n";
import { usePresence } from "@/lib/appJobs/usePresence";
import { type AppSort, sortAppRows } from "./appRows";
import { APP_COLUMN_LABEL, AppUsageCell } from "./AppUsageCells";
import { APP_COLUMNS } from "./columns";
import { ColumnsMenu } from "./ColumnsMenu";
import { useAppsUsage } from "./useAppsUsage";
import { setMonitorColumns, useMonitorColumns } from "./useMonitorColumns";
import styles from "./Monitor.module.css";

/** Every installed app with its CPU, memory and network use, in the columns the user picked. */
export function AppsUsage() {
  const { rows, failed, dockerDown } = useAppsUsage();
  const shown = useMonitorColumns().apps;
  const [sort, setSort] = useState<AppSort>("cpu");
  const presence = usePresence();
  const facts = useMemo(() => new Map(presence.apps.map((a) => [a.appId, a])), [presence.apps]);
  const nameOf = (id: string) => facts.get(id)?.appName ?? id;
  const sorted = rows ? sortAppRows(rows, sort, nameOf) : null;

  if (dockerDown) return <EmptyState icon={Container} title={t("monitor.apps.dockerDown")} description={t("monitor.retrying")} />;
  if (failed && !rows) return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} />;
  if (sorted?.length === 0) return <EmptyState icon={Boxes} title={t("monitor.apps.empty")} />;
  return (
    <section className={styles.section}>
      <div className={styles.tableBar}>
        <Segmented
          label={t("monitor.sortBy")}
          value={sort}
          onChange={setSort}
          options={[
            { value: "cpu", label: t("monitor.cpu") },
            { value: "memory", label: t("monitor.memory") },
            { value: "network", label: t("monitor.network") },
          ]}
        />
        <ColumnsMenu all={APP_COLUMNS} shown={shown} labelOf={(id) => t(APP_COLUMN_LABEL[id])} onChange={(apps) => setMonitorColumns({ apps })} />
      </div>
      <Card padding="none" className={styles.tableCard}>
        {!sorted ? (
          <Spinner label={t("common.loading")} className={styles.spinner} />
        ) : (
          <table className={styles.table}>
            <thead>
              <tr>
                <th scope="col" className={styles.nameCol}>{t("monitor.apps.name")}</th>
                {shown.map((c) => <th key={c} scope="col" className={styles.num}>{t(APP_COLUMN_LABEL[c])}</th>)}
              </tr>
            </thead>
            <tbody>
              {sorted.map((row) => (
                <tr key={row.id}>
                  <th scope="row" className={styles.nameCol}>
                    <span className={styles.appName}>
                      <AppIcon icon={Boxes} tone="indigo" size={22} src={facts.get(row.id)?.appIcon} />
                      <span className={styles.strong}>{nameOf(row.id)}</span>
                      {row.usage.containers.length === 0 && <span className={styles.muted}>{t("monitor.apps.stopped")}</span>}
                    </span>
                  </th>
                  {shown.map((c) => <AppUsageCell key={c} row={row} column={c} />)}
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>
    </section>
  );
}
