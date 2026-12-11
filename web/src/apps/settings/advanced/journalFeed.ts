// The system journal as a log feed for the shared log viewer.
import { canFollowLogs } from "@/api/apps";
import { followJournal, journalApi, type JournalEntryDto, type JournalPriorityDto, type JournalSource } from "@/api/journal";
import type { LogFeed, ViewLine } from "@/apps/installed/logs/logFeed";
import type { LogLevel } from "@/apps/installed/logs/logLevel";

const LEVEL: Record<JournalPriorityDto, LogLevel> = { error: "error", warning: "warn", notice: "info", info: "info", debug: "debug" };

/** One entry as a viewer line: the program as its service, the local time before the message. */
export function journalLine(entry: JournalEntryDto, time: Intl.DateTimeFormat): ViewLine {
  const urgent = entry.priority === "error" || entry.priority === "warning";
  return { service: entry.identifier, source: urgent ? "stderr" : "stdout", text: `${time.format(new Date(entry.at))} ${entry.message}`, level: LEVEL[entry.priority] };
}

/** The journal of `source`, read with times in `locale`. */
export function journalFeed(source: JournalSource, locale: string): LogFeed {
  const time = new Intl.DateTimeFormat(locale, { dateStyle: "short", timeStyle: "medium" });
  return {
    fileName: `laros-${source}-log.txt`,
    load: async (tail) => (await journalApi.read(source, tail)).map((e) => journalLine(e, time)),
    ...(canFollowLogs && {
      follow: (tail, onLine, onError) => followJournal(source, tail, (e) => onLine(journalLine(e, time)), onError),
    }),
  };
}
