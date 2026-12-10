// The severity a log line shows, read from the words apps usually print. Only used for colour,
// so a guess that misses is harmless: the line keeps its plain colour.
import type { LogLineDto } from "@/api/apps";

export type LogLevel = "error" | "warn" | "info" | "debug" | null;

const PATTERNS: [LogLevel, RegExp][] = [
  ["error", /\b(ERROR|ERR|FATAL|CRIT(ICAL)?|PANIC|EMERG)\b|level=(error|fatal)/i],
  ["warn", /\b(WARN(ING)?)\b|level=warn/i],
  ["debug", /\b(DEBUG|TRACE|DBG)\b|level=(debug|trace)/i],
  ["info", /\b(INFO|NOTICE)\b|level=info/i],
];

/** The first level word in the line's first 80 characters; stderr without one counts as a warning. */
export function logLevel(line: Pick<LogLineDto, "text" | "source">): LogLevel {
  const head = line.text.slice(0, 80);
  for (const [level, pattern] of PATTERNS) if (pattern.test(head)) return level;
  return line.source === "stderr" ? "warn" : null;
}
