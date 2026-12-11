import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { ProcessInfo, ProcessSort } from "@/api/contracts";
import { Card, EmptyState, Segmented, Spinner } from "@/design";
import { locale, type MessageKey, t } from "@/i18n";
import { formatBytes, formatPercent } from "@/lib/format";
import { CircleAlert } from "@/design/icons";
import { PROCESS_COLUMNS, type ProcessColumn } from "./columns";
import { ColumnsMenu } from "./ColumnsMenu";
import { setMonitorColumns, useMonitorColumns } from "./useMonitorColumns";
import styles from "./Monitor.module.css";

const LIMIT = 50;
const REFRESH_MS = 5_000;

const LABEL: Record<ProcessColumn, MessageKey> = {
  pid: "monitor.processes.pid",
  user: "monitor.processes.user",
  cpu: "monitor.cpu",
  memory: "monitor.processes.memory",
  command: "monitor.processes.command",
};

/** The cell of `column` for one process. */
function Cell({ p, column }: { p: ProcessInfo; column: ProcessColumn }) {
  if (column === "pid") return <td className={styles.num}>{p.pid}</td>;
  if (column === "user") return <td>{p.user}</td>;
  if (column === "cpu") return <td className={styles.num}>{formatPercent(p.cpuPercent, locale)}</td>;
  if (column === "memory") return <td className={styles.num}>{formatBytes(p.memoryBytes, locale)}</td>;
  return <td className={styles.command} title={p.command}>{p.command}</td>;
}

/** Polls the heaviest processes while mounted. */
function useProcesses(sort: ProcessSort) {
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
  return { rows, failed };
}

/** The 50 heaviest processes by CPU or memory, refreshed every 5 seconds, in the columns the user picked. */
export function Processes() {
  const [sort, setSort] = useState<ProcessSort>("cpu");
  const { rows, failed } = useProcesses(sort);
  const shown = useMonitorColumns().processes;

  if (failed && !rows) return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} />;
  return (
    <section className={styles.section}>
      <div className={styles.tableBar}>
        <p className={styles.muted}>{t("monitor.processes.top", { n: LIMIT })}</p>
        <div className={styles.barEnd}>
          <Segmented
            label={t("monitor.sortBy")}
            value={sort}
            onChange={setSort}
            options={[{ value: "cpu", label: t("monitor.cpu") }, { value: "memory", label: t("monitor.memory") }]}
          />
          <ColumnsMenu all={PROCESS_COLUMNS} shown={shown} labelOf={(id) => t(LABEL[id])} onChange={(processes) => setMonitorColumns({ processes })} />
        </div>
      </div>
      <Card padding="none" className={styles.tableCard}>
        {!rows ? (
          <Spinner label={t("common.loading")} className={styles.spinner} />
        ) : (
          <table className={styles.table}>
            <thead>
              <tr>
                <th scope="col" className={styles.nameCol}>{t("monitor.processes.name")}</th>
                {shown.map((c) => <th key={c} scope="col" className={c === "user" || c === "command" ? undefined : styles.num}>{t(LABEL[c])}</th>)}
              </tr>
            </thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p.pid}>
                  <th scope="row" className={styles.nameCol}>{p.name}</th>
                  {shown.map((c) => <Cell key={c} p={p} column={c} />)}
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>
    </section>
  );
}
