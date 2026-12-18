// The shared viewer reads either container output or the system journal.
import { appsApi, canFollowLogs, followLogs, logsDownloadUrl, type LogLineDto } from "@/api/apps";
import type { LogFieldDto } from "@/api/generated/LogFieldDto";
import type { LogLevel } from "./logLevel";
import type { LogDates } from "./logTime";
import { stripAnsi } from "./stripAnsi";

/** An output line with optional metadata supplied by its source. */
export type ViewLine = LogLineDto & {
  at?: string;
  level?: LogLevel;
  target?: string;
  fields?: readonly LogFieldDto[];
  origin?: "app" | "system";
};

/** A source of log lines. A new source starts the viewer over. */
export type LogFeed = {
  fileName: string;
  journal?: boolean;
  dates?: LogDates;
  load: (tail: number) => Promise<ViewLine[]>;
  /** Address of a server-made download of one service or all; without it the lines on screen are saved. */
  downloadUrl?: (service: string | null) => string;
  /** Starts at the requested tail, then streams new lines until the returned cleanup runs. */
  follow?: (tail: number, onLine: (line: ViewLine) => void, onError: () => void) => () => void;
};

function clean(line: LogLineDto): ViewLine {
  return { ...line, text: stripAnsi(line.text), service: stripAnsi(line.service) };
}

/** The output of an app's containers. */
export function appLogFeed(appId: string): LogFeed {
  return {
    fileName: appId + "-logs.txt",
    load: async (tail) => (await appsApi.logs(appId, tail)).map(clean),
    downloadUrl: (service) => logsDownloadUrl(appId, service),
    ...(canFollowLogs && { follow: (tail, onLine, onError) => followLogs(appId, tail, (line) => onLine(clean(line)), onError) }),
  };
}
