import { ArrowDown } from "@/design/icons";
import { useEffect, useMemo, useState } from "react";
import { Button } from "@/design";
import { t } from "@/i18n";
import { useStickToBottom } from "@/lib/appJobs/useStickToBottom";
import { appLogFeed, type LogFeed, type ViewLine } from "./logFeed";
import { logLevel } from "./logLevel";
import { downloadText, highlight, matchingLines, services, stepMatch } from "./logSearch";
import { LogToolbar } from "./LogToolbar";
import { saveFile } from "./saveFile";
import styles from "./LogViewer.module.css";

const TAIL = 200;
/** Lines kept on screen while following; older ones drop off the top. */
const KEEP = 2000;

/** App `appId`'s container output in a {@link LogFeedViewer}. */
export function LogViewer({ appId }: { appId: string }) {
  const feed = useMemo(() => appLogFeed(appId), [appId]);
  return <LogFeedViewer feed={feed} />;
}

/**
 * A feed's recent lines, then live ones (where it can stream), with search, a service filter,
 * download and pause. Keyed by source by its parent, so another source starts from an empty view.
 */
export function LogFeedViewer({ feed }: { feed: LogFeed }) {
  const [lines, setLines] = useState<ViewLine[]>([]);
  const [paused, setPaused] = useState(false);
  const [failed, setFailed] = useState(false);
  const [query, setQuery] = useState("");
  const [service, setService] = useState("");
  const [current, setCurrent] = useState(0);

  useEffect(() => {
    // Paused keeps what is on screen; resuming starts over from the last lines.
    if (paused) return undefined;
    if (!feed.follow) {
      let live = true;
      feed.load(TAIL).then((l) => live && setLines(l), () => live && setFailed(true));
      return () => {
        live = false;
      };
    }
    return feed.follow(TAIL, (line) => setLines((old) => [...old.slice(-(KEEP - 1)), line]), () => setFailed(true));
  }, [feed, paused]);

  const visible = useMemo(() => (service ? lines.filter((l) => l.service === service) : lines), [lines, service]);
  const hits = useMemo(() => matchingLines(visible, query), [visible, query]);
  const at = hits.length === 0 ? -1 : Math.min(current, hits.length - 1);
  const target = at >= 0 ? hits[at] : undefined;
  const { ref: box, following, onScroll, jump } = useStickToBottom<HTMLPreElement>();

  // Bring the current match into view when it changes.
  useEffect(() => {
    if (target === undefined) return;
    box.current?.querySelector(`[data-line="${target}"]`)?.scrollIntoView?.({ block: "center" });
  }, [box, target]);

  const toggle = () => {
    if (paused) {
      setLines([]);
      setFailed(false);
    }
    setPaused(!paused);
  };
  // A new search starts at the newest match.
  const search = (next: string) => (setQuery(next), setCurrent(Number.MAX_SAFE_INTEGER));
  const download = () => {
    if (feed.downloadUrl) return saveFile(feed.downloadUrl(service || null), "");
    const url = URL.createObjectURL(new Blob([downloadText(visible)], { type: "text/plain" }));
    saveFile(url, feed.fileName);
    setTimeout(() => URL.revokeObjectURL(url), 1_000);
  };

  return (
    <div className={`${styles.logs} sq`}>
      <LogToolbar
        state={failed ? "failed" : paused ? "paused" : "live"}
        onTogglePause={toggle}
        query={query}
        onQuery={search}
        hits={hits.length}
        at={at}
        onStep={(step) => setCurrent(stepMatch(Math.max(at, 0), hits.length, step))}
        services={services(lines)}
        service={service}
        onService={setService}
        onDownload={download}
      />
      <div className={styles.frame}>
        <pre ref={box} className={styles.box} aria-label={t("installed.logs")} onScroll={onScroll}>
          {visible.map((l, i) => (
            // Lines have no id; their position in this append-only list is stable.
            // oxlint-disable-next-line react/no-array-index-key
            <span key={i} data-line={i} className={styles.line} data-level={l.level ?? logLevel(l) ?? undefined} data-current={i === target || undefined}>
              {l.service && <span className={styles.service}>{l.service}</span>}
              <span className={styles.text}>
                {highlight(l.text, query).map((piece, n) =>
                  // oxlint-disable-next-line react/no-array-index-key
                  piece.hit ? <mark key={n} className={styles.hit}>{piece.text}</mark> : piece.text,
                )}
              </span>
              {"\n"}
            </span>
          ))}
        </pre>
        {!following && (
          <Button size="sm" variant="secondary" className={styles.latest} icon={<ArrowDown aria-hidden="true" />} onClick={jump}>
            {t("installed.logsLatest")}
          </Button>
        )}
      </div>
    </div>
  );
}
