import type { ViewLine } from "./logFeed";
import { logLevel, type LogLevel } from "./logLevel";
import { defaultLogDates, localIso } from "./logTime";
import { stripAnsi } from "./stripAnsi";

/** A severity threshold, except debug, which shows debug entries only. */
export type LevelFilter = "all" | NonNullable<LogLevel>;

/** The selected severities and the optional origin or container service. */
export type LogFilters = { level: LevelFilter; source: string };

/** Consecutive repeats of a log entry, with bounds in the original buffer. */
export type LogGroup = { line: ViewLine; start: number; end: number; lastAt?: string; day?: string };

/** Uses the supplied level or the existing container severity guess. */
export function viewLevel(line: ViewLine): NonNullable<LogLevel> {
  return line.level ?? logLevel(line) ?? "info";
}

/** The full tracing target, or the program or service if a target was unavailable. */
export function logTarget(line: ViewLine): string {
  return line.target ?? line.service;
}

const SEVERITY = { debug: 0, info: 1, warn: 2, error: 3 };

/** Filters by severity and by origin for the journal or service for containers. */
export function matchesFilters(line: ViewLine, filters: LogFilters): boolean {
  const level = viewLevel(line);
  const threshold = filters.level;
  const source = line.origin ?? line.service;
  return (!filters.source || source === filters.source)
    && (threshold === "all" || (threshold === "debug" ? level === "debug" : SEVERITY[level] >= SEVERITY[threshold]));
}

function repeats(first: ViewLine, next: ViewLine): boolean {
  const fields = first.fields ?? [];
  const other = next.fields ?? [];
  return first.service === next.service && first.origin === next.origin
    && viewLevel(first) === viewLevel(next) && first.target === next.target && first.text === next.text
    && fields.length === other.length && fields.every((f, i) => f.key === other[i]?.key && f.value === other[i]?.value);
}

/** Group adjacent repeats while keeping the boundary between local calendar days. */
export function groupLines(lines: readonly ViewLine[], formatDay = defaultLogDates.day): LogGroup[] {
  const groups: LogGroup[] = [];
  for (const [index, line] of lines.entries()) {
    const day = formatDay(line.at);
    const previous = groups.at(-1);
    if (previous && previous.day === day && repeats(previous.line, line)) {
      previous.end = index + 1;
      previous.lastAt = line.at;
    } else {
      groups.push({ line, day, start: index, end: index + 1 });
    }
  }
  return groups;
}

/** The event fields in key=value form, quoting values that contain whitespace or escapes. */
export function logFieldsText(fields: ViewLine["fields"]): string {
  return (fields ?? []).map(({ key, value }) => {
    const clean = stripAnsi(value);
    return key + "=" + (/\s|["\\]/.test(clean) ? JSON.stringify(clean) : clean);
  }).join(" ");
}

/** Plain text for copy and download, with a local ISO clock when available. */
export function cleanLogText(lines: readonly ViewLine[]): string {
  return lines.map((line) => {
    const at = localIso(line.at);
    const target = logTarget(line);
    const text = [line.text, logFieldsText(line.fields)].filter(Boolean).join(" ");
    return stripAnsi([at, viewLevel(line).toUpperCase(), target && target + ":", text].filter(Boolean).join(" ")) + "\n";
  }).join("");
}
