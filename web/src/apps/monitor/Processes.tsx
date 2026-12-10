import { ChevronDown } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../../api/client";
import type { ProcessInfo, ProcessSort } from "../../api/contracts";
import { locale, t } from "../../i18n";
import { formatBytes, formatPercent } from "../../lib/format";

const LIMIT = 50;
const REFRESH_MS = 5_000;

export function Processes({ sort, onSort: setSort }: { sort: ProcessSort; onSort: (sort: ProcessSort) => void }) {
  const [rows, setRows] = useState<ProcessInfo[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let live = true;
    const load = () =>
      api.processes(sort, LIMIT).then(
        (list) => {
          if (!live) return;
          setRows(list);
          setFailed(false);
        },
        () => live && setFailed(true),
      );
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [sort]);

  const sortButton = (key: ProcessSort, label: string) => (
    <th scope="col" className="num" aria-sort={sort === key ? "descending" : "none"}>
      <button type="button" className={`th-sort${sort === key ? " is-active" : ""}`} onClick={() => setSort(key)}>
        {label}
        {sort === key && <ChevronDown aria-hidden="true" />}
      </button>
    </th>
  );

  return (
    <section className="panel panel-table sq" aria-labelledby="monitor-processes">
      <header className="panel-head">
        <h3 id="monitor-processes">{t("monitor.processes")}</h3>
        <span className="muted small">{t("monitor.processes.top", { n: LIMIT })}</span>
      </header>
      {failed && <p className="form-error">{t("common.loadFailed")}</p>}
      {!rows ? (
        <p className="muted pad">{t("common.loading")}</p>
      ) : (
        <div className="table-scroll">
          <table className="proc-table">
            <thead>
              <tr>
                <th scope="col">{t("monitor.processes.name")}</th>
                <th scope="col" className="num col-pid">{t("monitor.processes.pid")}</th>
                <th scope="col" className="col-user">{t("monitor.processes.user")}</th>
                {sortButton("cpu", t("monitor.cpu"))}
                {sortButton("memory", t("monitor.processes.memory"))}
                <th scope="col" className="col-cmd">{t("monitor.processes.command")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p.pid}>
                  <td className="proc-name">{p.name}</td>
                  <td className="num col-pid">{p.pid}</td>
                  <td className="col-user">{p.user}</td>
                  <td className="num">{formatPercent(p.cpuPercent, locale)}</td>
                  <td className="num">{formatBytes(p.memoryBytes, locale)}</td>
                  <td className="col-cmd" title={p.command}>
                    {p.command}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
