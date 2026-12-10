// Pure rules for a job's log as the "Install log" shows it: lines arrive more than once (a
// replay after a reconnect), and copying gives plain text.
import type { JobLogLineDto } from "@/api/appJobs";

/** Lines kept on screen, as many as the server keeps. */
export const JOB_LOG_KEEP = 2000;

/** `current` with the lines of `incoming` it does not have yet (by `seq`), the newest `JOB_LOG_KEEP`. */
export function mergeLines(current: readonly JobLogLineDto[], incoming: readonly JobLogLineDto[]): JobLogLineDto[] {
  const last = current.at(-1)?.seq ?? 0;
  const fresh = incoming.filter((l) => l.seq > last).sort((a, b) => a.seq - b.seq);
  if (fresh.length === 0) return current as JobLogLineDto[];
  return [...current, ...fresh].slice(-JOB_LOG_KEEP);
}

/** The log as text, one `time LEVEL text` line each, for the clipboard. */
export function logText(lines: readonly JobLogLineDto[]): string {
  return lines.map((l) => `${l.at} ${l.level.toUpperCase().padEnd(5)} ${l.text}`).join("\n");
}
