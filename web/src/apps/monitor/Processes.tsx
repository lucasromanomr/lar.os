import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ProcessInfo, ProcessSort } from "@/api/contracts";
import { Card, EmptyState, Segmented, Spinner } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, formatPercent } from "@/lib/format";
import { CircleAlert } from "@/design/icons";
import styles from "./Monitor.module.css";

const LIMIT = 50;
const REFRESH_MS = 5_000;

/** The 50 heaviest processes by CPU or memory, refreshed every 5 seconds. */
export function Processes() {
  const [sort, setSort] = useState<ProcessSort>("cpu");
  const [rows, setRows] = useState<ProcessInfo[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let live = true;
    const load = () =>
      api.processes(sort, LIMIT).then(
        (list) => live && (setRows(list), setFailed(false)),
        () => live && setFailed(true),
      );
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [sort]);

  if (failed && !rows) return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} />;
  return (
    <section className={styles.section}>
      <div className={styles.tableBar}>
        <p className={styles.muted}>{t("monitor.processes.top", { n: LIMIT })}</p>
        <Segmented
          label={t("monitor.sortBy")}
          value={sort}
          onChange={setSort}
          options={[{ value: "cpu", label: t("monitor.cpu") }, { value: "memory", label: t("monitor.memory") }]}
        />
      </div>
      <Card padding="none" className={styles.tableCard}>
        {!rows ? (
          <Spinner label={t("common.loading")} className={styles.spinner} />
        ) : (
          <table className={styles.table}>
            <thead>
              <tr>
                <th scope="col">{t("monitor.processes.name")}</th>
                <th scope="col" className={styles.num}>{t("monitor.processes.pid")}</th>
                <th scope="col" className={styles.hideNarrow}>{t("monitor.processes.user")}</th>
                <th scope="col" className={styles.num}>{t("monitor.cpu")}</th>
                <th scope="col" className={styles.num}>{t("monitor.processes.memory")}</th>
                <th scope="col" className={styles.hideNarrow}>{t("monitor.processes.command")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p.pid}>
                  <td className={styles.strong}>{p.name}</td>
                  <td className={styles.num}>{p.pid}</td>
                  <td className={styles.hideNarrow}>{p.user}</td>
                  <td className={styles.num}>{formatPercent(p.cpuPercent, locale)}</td>
                  <td className={styles.num}>{formatBytes(p.memoryBytes, locale)}</td>
                  <td className={`${styles.command} ${styles.hideNarrow}`} title={p.command}>{p.command}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>
    </section>
  );
}
