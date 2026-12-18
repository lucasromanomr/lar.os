import { useEffect, useMemo, useRef, useState } from "react";
import { Button, useElementWidth, useMediaQuery } from "@/design";
import { ArrowDown } from "@/design/icons";
import { t } from "@/i18n";
import { useStickToBottom } from "@/lib/appJobs/useStickToBottom";
import { copyText } from "@/lib/clipboard/copyText";
import type { LogFeed, ViewLine } from "./logFeed";
import { LogFeedRows } from "./LogFeedRows";
import { cleanLogText, groupLines, matchesFilters, type LogFilters } from "./logRows";
import { matchingLines, services, stepMatch } from "./logSearch";
import { defaultLogDates } from "./logTime";
import { LogToolbar } from "./LogToolbar";
import { saveFile } from "./saveFile";
import { useLogFeed } from "./useLogFeed";
import styles from "./LogViewer.module.css";

/** The recent and live output of a log source, with search, filters and export. */
export function LogFeedViewer({ feed }: { feed: LogFeed }) {
  const { lines, base, paused, failed, toggle } = useLogFeed(feed);
  const [query, setQuery] = useState("");
  const [filters, setFilters] = useState<LogFilters>({ level: "all", source: "" });
  const [current, setCurrent] = useState(0);
  const [toast, setToast] = useState<boolean | null>(null);
  const frame = useRef<HTMLDivElement>(null);
  const width = useElementWidth(frame);
  const touch = useMediaQuery("(hover: none), (pointer: coarse)");
  const { ref: box, following, onScroll, jump } = useStickToBottom<HTMLDivElement>();
  const dates = feed.dates ?? defaultLogDates;
  const groups = useMemo(() => groupLines(lines, dates.day).filter(({ line }) => matchesFilters(line, filters)), [lines, dates, filters]);
  const hits = useMemo(() => matchingLines(groups.map(({ line }) => line), query), [groups, query]);
  const at = hits.length === 0 ? -1 : Math.min(current, hits.length - 1);
  const target = hits[at];

  useEffect(() => {
    if (target !== undefined) box.current?.querySelector('[data-line="' + target + '"]')?.scrollIntoView?.({ block: "center" });
  }, [box, target]);
  useEffect(() => {
    if (toast === null) return undefined;
    const timer = setTimeout(() => setToast(null), 2500);
    return () => clearTimeout(timer);
  }, [toast]);

  const visible = () => groups.flatMap((group) => lines.slice(group.start, group.end));
  const copy = (selection: ViewLine[]) => {
    setToast(null);
    void copyText(cleanLogText(selection), frame.current ?? document.body).then(setToast);
  };
  const download = () => {
    if (feed.downloadUrl) return saveFile(feed.downloadUrl(filters.source || null), "");
    const url = URL.createObjectURL(new Blob([cleanLogText(visible())], { type: "text/plain" }));
    saveFile(url, feed.fileName);
    setTimeout(() => URL.revokeObjectURL(url), 1_000);
  };
  const search = (next: string) => { setQuery(next); setCurrent(Number.MAX_SAFE_INTEGER); };

  return (
    <div ref={frame} className={styles.logs + " sq"}>
      <LogToolbar
        state={paused ? "paused" : failed ? "failed" : "live"} onTogglePause={toggle}
        query={query} onQuery={search} hits={hits.length} at={at}
        onStep={(step) => setCurrent(stepMatch(Math.max(at, 0), hits.length, step))}
        services={feed.journal ? [] : services(lines)} compact={touch || width < 560} journal={feed.journal}
        filters={filters} onFilters={setFilters} hasLines={groups.length > 0}
        onCopy={() => copy(visible())} onDownload={download}
      />
      <div className={styles.frame}>
        <LogFeedRows box={box} groups={groups} base={base} query={query} target={target} touch={touch} formatTime={dates.time} onScroll={onScroll}
          onCopy={(group) => copy([group.line])} />
        {!following && (
          <Button size="sm" variant="secondary" className={styles.latest} icon={<ArrowDown aria-hidden="true" />} onClick={jump}>
            {t("installed.logsLatest")}
          </Button>
        )}
        <div role="status" className={toast === null ? "sr-only" : styles.toast}>
          {toast !== null && t(toast ? "installed.logsCopied" : "installed.logsCopyFailed")}
        </div>
      </div>
    </div>
  );
}
