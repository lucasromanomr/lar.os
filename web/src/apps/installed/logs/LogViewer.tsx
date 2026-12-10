import { Pause, Play } from "@/design/icons";
import { useEffect, useRef, useState } from "react";
import { appsApi, canFollowLogs, followLogs, type LogLineDto } from "@/api/apps";
import { IconButton } from "@/design";
import { t } from "@/i18n";
import { logLevel } from "./logLevel";
import styles from "./LogViewer.module.css";

const TAIL = 200;
/** Lines kept on screen while following; older ones drop off the top. */
const KEEP = 2000;

/**
 * The app's recent output, then live lines (where the server can stream), with pause. Keyed
 * by app by its parent, so another app starts from an empty view.
 */
export function LogViewer({ appId }: { appId: string }) {
  const [lines, setLines] = useState<LogLineDto[]>([]);
  const [paused, setPaused] = useState(false);
  const [failed, setFailed] = useState(false);
  const box = useRef<HTMLPreElement>(null);

  useEffect(() => {
    // Paused keeps what is on screen; resuming starts over from the last lines.
    if (paused) return undefined;
    if (!canFollowLogs) {
      let live = true;
      appsApi.logs(appId, TAIL).then((l) => live && setLines(l), () => live && setFailed(true));
      return () => {
        live = false;
      };
    }
    return followLogs(appId, TAIL, (line) => setLines((old) => [...old.slice(-(KEEP - 1)), line]), () => setFailed(true));
  }, [appId, paused]);

  // Stick to the bottom as lines arrive.
  useEffect(() => {
    const el = box.current;
    if (el && lines.length > 0) el.scrollTop = el.scrollHeight;
  }, [lines]);

  const toggle = () => {
    if (paused) {
      setLines([]);
      setFailed(false);
    }
    setPaused(!paused);
  };
  const state = failed ? "failed" : paused ? "paused" : "live";

  return (
    <div className={`${styles.logs} sq`}>
      <div className={styles.bar}>
        <span className={styles.state} data-state={state}>
          <span className={styles.light} aria-hidden="true" />
          {t(failed ? "installed.logsFailed" : paused ? "installed.logsPaused" : "installed.logsLive")}
        </span>
        <IconButton label={t(paused ? "installed.resume" : "installed.pause")} size="sm" variant="ghost" onClick={toggle}>
          {paused ? <Play aria-hidden="true" /> : <Pause aria-hidden="true" />}
        </IconButton>
      </div>
      <pre ref={box} className={styles.box} aria-label={t("installed.logs")}>
        {lines.map((l, i) => (
          // Lines have no id; their position in this append-only list is stable.
          // oxlint-disable-next-line react/no-array-index-key
          <span key={i} className={styles.line} data-level={logLevel(l) ?? undefined}>
            {l.service && <span className={styles.service}>{l.service}</span>}
            <span className={styles.text}>{l.text}</span>
            {"\n"}
          </span>
        ))}
      </pre>
    </div>
  );
}
