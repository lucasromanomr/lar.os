// The system journal as a feed for the shared log viewer.
import { canFollowLogs } from "@/api/apps";
import { followJournal, journalApi, type JournalEntryDto, type JournalPriorityDto, type JournalSource } from "@/api/journal";
import type { LogFeed, ViewLine } from "@/apps/installed/logs/logFeed";
import type { LogLevel } from "@/apps/installed/logs/logLevel";
import { logDates } from "@/apps/installed/logs/logTime";

const LEVEL: Record<JournalPriorityDto, LogLevel> = { error: "error", warning: "warn", notice: "info", info: "info", debug: "debug" };

/** The journal entry's display metadata. systemd and kernel entries have system origin. */
export function journalLine(entry: JournalEntryDto): ViewLine {
  const urgent = entry.priority === "error" || entry.priority === "warning";
  return {
    service: entry.identifier,
    source: urgent ? "stderr" : "stdout",
    at: entry.at,
    text: entry.message,
    level: LEVEL[entry.priority],
    ...(entry.target && { target: entry.target }),
    fields: entry.fields ?? [],
    origin: entry.identifier === "systemd" || entry.identifier === "kernel" ? "system" : "app",
  };
}

/** The journal of the selected source as a tail or live feed, with localized dates. */
export function journalFeed(source: JournalSource, locale: string): LogFeed {
  return {
    fileName: "laros-" + source + "-log.txt",
    journal: true,
    dates: logDates(locale),
    load: async (tail) => (await journalApi.read(source, tail)).map(journalLine),
    ...(canFollowLogs && {
      follow: (tail, onLine, onError) => followJournal(source, tail, (e) => onLine(journalLine(e)), onError),
    }),
  };
}
