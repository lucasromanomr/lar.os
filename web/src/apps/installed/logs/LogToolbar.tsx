import { ChevronDown, ChevronUp, Copy, Download, Pause, Play } from "@/design/icons";
import { IconButton, SearchField } from "@/design";
import { t } from "@/i18n";
import type { LogFilters as Selection } from "./logRows";
import { LogFilters } from "./LogFilters";
import styles from "./LogToolbar.module.css";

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
  compact: boolean;
  journal?: boolean;
  filters: Selection;
  onFilters: (filters: Selection) => void;
  hasLines: boolean;
  onCopy: () => void;
  onDownload: () => void;
};

/** The log viewer's bar: live state, search with next and previous, service filter, download, pause. */
export function LogToolbar(p: Props) {
  const paused = p.state === "paused";
  return (
    <div className={styles.bar}>
      <span className={styles.state} data-state={p.state} role="status">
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
        <IconButton label={t("installed.logsPrevious")} size="sm" variant="ghost" className={styles.control} disabled={p.hits === 0} onClick={() => p.onStep(-1)}>
          <ChevronUp aria-hidden="true" />
        </IconButton>
        <IconButton label={t("installed.logsNext")} size="sm" variant="ghost" className={styles.control} disabled={p.hits === 0} onClick={() => p.onStep(1)}>
          <ChevronDown aria-hidden="true" />
        </IconButton>
      </div>
      <span className={styles.tools}>
        <LogFilters compact={p.compact} journal={p.journal} services={p.services} value={p.filters} onChange={p.onFilters} />
        <IconButton label={t("installed.logsCopy")} size="sm" variant="ghost" className={styles.control} disabled={!p.hasLines} onClick={p.onCopy}>
          <Copy aria-hidden="true" />
        </IconButton>
        <IconButton label={t("installed.logsDownload")} size="sm" variant="ghost" className={styles.control} disabled={!p.hasLines} onClick={p.onDownload}>
          <Download aria-hidden="true" />
        </IconButton>
        <IconButton label={t(paused ? "installed.resume" : "installed.pause")} size="sm" variant="ghost" className={styles.control} onClick={p.onTogglePause}>
          {paused ? <Play aria-hidden="true" /> : <Pause aria-hidden="true" />}
        </IconButton>
      </span>
    </div>
  );
}
