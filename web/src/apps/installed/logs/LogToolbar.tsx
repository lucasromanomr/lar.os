import { ChevronDown, ChevronUp, Download, Pause, Play } from "@/design/icons";
import { IconButton, SearchField, Select } from "@/design";
import { t } from "@/i18n";
import styles from "./LogViewer.module.css";

type Props = {
  state: "live" | "paused" | "failed";
  onTogglePause: () => void;
  query: string;
  onQuery: (query: string) => void;
  /** Lines the search found, and which of them is current (`-1` for none). */
  hits: number;
  at: number;
  onStep: (step: 1 | -1) => void;
  /** Services of the app; the filter shows only when there are several. */
  services: readonly string[];
  service: string;
  onService: (service: string) => void;
  onDownload: () => void;
};

/** The log viewer's bar: live state, search with next and previous, service filter, download, pause. */
export function LogToolbar(p: Props) {
  const paused = p.state === "paused";
  const options = [{ value: "", label: t("installed.logsAllServices") }, ...p.services.map((s) => ({ value: s, label: s }))];
  return (
    <div className={styles.bar}>
      <span className={styles.state} data-state={p.state}>
        <span className={styles.light} aria-hidden="true" />
        {t(p.state === "failed" ? "installed.logsFailed" : paused ? "installed.logsPaused" : "installed.logsLive")}
      </span>
      <div className={styles.search}>
        <SearchField value={p.query} onChange={p.onQuery} placeholder={t("installed.logsSearch")} clearLabel={t("installed.logsSearchClear")} className={styles.searchField} />
        {p.query.trim() && (
          <span className={styles.count} aria-live="polite">
            {p.hits === 0 ? t("installed.logsNoMatch") : t("installed.logsMatch", { at: p.at + 1, count: p.hits })}
          </span>
        )}
        <IconButton label={t("installed.logsPrevious")} size="sm" variant="ghost" disabled={p.hits === 0} onClick={() => p.onStep(-1)}>
          <ChevronUp aria-hidden="true" />
        </IconButton>
        <IconButton label={t("installed.logsNext")} size="sm" variant="ghost" disabled={p.hits === 0} onClick={() => p.onStep(1)}>
          <ChevronDown aria-hidden="true" />
        </IconButton>
      </div>
      <span className={styles.tools}>
        {p.services.length > 1 && <Select options={options} value={p.service} onChange={p.onService} label={t("installed.logsService")} hideLabel className={styles.service} />}
        <IconButton label={t("installed.logsDownload")} size="sm" variant="ghost" onClick={p.onDownload}>
          <Download aria-hidden="true" />
        </IconButton>
        <IconButton label={t(paused ? "installed.resume" : "installed.pause")} size="sm" variant="ghost" onClick={p.onTogglePause}>
          {paused ? <Play aria-hidden="true" /> : <Pause aria-hidden="true" />}
        </IconButton>
      </span>
    </div>
  );
}
