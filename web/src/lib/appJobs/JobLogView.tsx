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

const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" });

/** Local time of a line, as `10:42:07`. */
function time(line: JobLogLineDto): string {
  const at = new Date(line.at);
  return Number.isNaN(at.getTime()) ? "" : clock.format(at);
}

async function copyLog(text: string, box: HTMLPreElement | null): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // The Clipboard API needs HTTPS. LarOS also runs on local HTTP.
    if (!box?.parentElement) return false;
    const active = document.activeElement;
    const field = document.createElement("textarea");
    field.className = styles.clipboard ?? "";
    field.value = text;
    field.readOnly = true;
    box.parentElement.append(field);
    field.select();
    try {
      return document.execCommand("copy");
    } catch {
      return false;
    } finally {
      field.remove();
      if (active instanceof HTMLElement) active.focus({ preventScroll: true });
    }
  }
}

/**
 * A job's log as a small console: live state, copy, and the lines coloured by level. It follows
 * new lines until the person scrolls up; a "latest" button brings it back.
 */
export function JobLogView({ log }: { log: JobLogState }) {
  const failedJob = log.job?.phase === "failed";
  const state = log.failed ? "unreadable" : !log.ended ? "live" : failedJob ? "failed" : "done";
  // A finished job that broke a rule shows that rule in the user's language.
  const status = log.ended && !log.failed && log.job?.errorCode
    ? apiErrorText(ruleError(log.job.errorCode, log.job.errorParams), {}, `joblog.${state}`)
    : undefined;
  return <LogConsole lines={log.lines} state={state} status={status} />;
}

type ConsoleState = "unreadable" | "live" | "failed" | "done";

/** The shared console for installer actions, with a copy button and keyboard scrolling. */
export function LogConsole({ lines, state, status }: { lines: readonly JobLogLineDto[]; state: ConsoleState; status?: string }) {
  const { ref, following, onScroll, jump } = useStickToBottom<HTMLPreElement>();
  const [copied, setCopied] = useState(false);

  const copy = () => {
    void copyLog(logText(lines), ref.current).then((ok) => {
      if (!ok) {
        if (ref.current) window.getSelection()?.selectAllChildren(ref.current);
        return;
      }
      setCopied(true);
      setTimeout(() => setCopied(false), 1_500);
    });
  };

  return (
    <div className={`${styles.log} sq`}>
      <div className={styles.bar}>
        <span className={styles.state} data-state={state === "unreadable" ? "failed" : state} role="status">
          <span className={styles.light} aria-hidden="true" />
          <span>{status ?? t(`joblog.${state}`)}</span>
        </span>
        <span className={styles.tools}>
          {!following && (
            <Button size="sm" variant="plain" icon={<ArrowDown aria-hidden="true" />} onClick={jump}>
              {t("joblog.latest")}
            </Button>
          )}
          <IconButton label={t(copied ? "joblog.copied" : "joblog.copy")} size="sm" variant="ghost" onClick={copy} disabled={lines.length === 0}>
            {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
          </IconButton>
        </span>
      </div>
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- the scrollable log needs a keyboard focus target */}
      <pre ref={ref} className={styles.box} onScroll={onScroll} tabIndex={0} aria-label={t("joblog.lines")}>
        {lines.length === 0 && <span className={styles.empty}>{t(state === "unreadable" ? "joblog.unreadable" : "joblog.waiting")}</span>}
        {lines.map((line) => (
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
