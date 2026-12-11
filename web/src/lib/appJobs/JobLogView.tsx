import { ArrowDown, Check, Copy } from "@/design/icons";
import { useState } from "react";
import type { JobLogLineDto } from "@/api/appJobs";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { Button, IconButton } from "@/design";
import { locale, t } from "@/i18n";
import { logText } from "./jobLog";
import type { JobLogState } from "./useJobLog";
import { useStickToBottom } from "./useStickToBottom";
import styles from "./JobLog.module.css";

const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit" });

/** Local time of a line, as `10:42:07`. */
function time(line: JobLogLineDto): string {
  const at = new Date(line.at);
  return Number.isNaN(at.getTime()) ? "" : clock.format(at);
}

/**
 * A job's log as a small console: live state, copy, and the lines coloured by level. It follows
 * new lines until the person scrolls up; a "latest" button brings it back.
 */
export function JobLogView({ log }: { log: JobLogState }) {
  const { ref, following, onScroll, jump } = useStickToBottom<HTMLPreElement>();
  const [copied, setCopied] = useState(false);
  const failedJob = log.job?.phase === "failed";
  const state = log.failed ? "failed" : !log.ended ? "live" : failedJob ? "failed" : "done";
  const stateKey = log.failed ? "joblog.unreadable" : !log.ended ? "joblog.live" : failedJob ? "joblog.failed" : "joblog.done";
  const status = log.ended && !log.failed && log.job?.errorCode
    ? apiErrorText(ruleError(log.job.errorCode, log.job.errorParams), {}, stateKey)
    : t(stateKey);

  const copy = () => {
    void navigator.clipboard?.writeText(logText(log.lines)).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 1_500);
    });
  };

  return (
    <div className={`${styles.log} sq`}>
      <div className={styles.bar}>
        <span className={styles.state} data-state={state} role="status">
          <span className={styles.light} aria-hidden="true" />
          <span>{status}</span>
        </span>
        <span className={styles.tools}>
          {!following && (
            <Button size="sm" variant="plain" icon={<ArrowDown aria-hidden="true" />} onClick={jump}>
              {t("joblog.latest")}
            </Button>
          )}
          <IconButton label={t(copied ? "joblog.copied" : "joblog.copy")} size="sm" variant="ghost" onClick={copy} disabled={log.lines.length === 0}>
            {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
          </IconButton>
        </span>
      </div>
      <pre ref={ref} className={styles.box} onScroll={onScroll} aria-label={t("joblog.lines")}>
        {log.lines.length === 0 && <span className={styles.empty}>{t(log.failed ? "joblog.unreadable" : "joblog.waiting")}</span>}
        {log.lines.map((line) => (
          <span key={line.seq} className={styles.line} data-level={line.level}>
            <span className={styles.time}>{time(line)}</span>
            <span className={styles.text}>{line.text}</span>
            {"\n"}
          </span>
        ))}
      </pre>
    </div>
  );
}
