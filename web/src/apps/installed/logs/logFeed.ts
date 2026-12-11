// Where a log viewer gets its lines: an app's containers or, in Settings > Advanced, the system
// journal. The viewer itself does not care which.
import { appsApi, canFollowLogs, followLogs, logsDownloadUrl, type LogLineDto } from "@/api/apps";
import type { LogLevel } from "./logLevel";

/** A line on screen: an output line, with its level when the source knows it (else it is guessed). */
export type ViewLine = LogLineDto & { level?: LogLevel };

/** A source of log lines. Keep one per source stable (memoize it): a new one starts over. */
export type LogFeed = {
  /** Name of the file saved when the lines on screen are downloaded. */
  fileName: string;
  /** The last `tail` lines. */
  load: (tail: number) => Promise<ViewLine[]>;
  /** The last `tail` lines, then live ones; absent where the source cannot stream. Returns a stop function. */
  follow?: (tail: number, onLine: (line: ViewLine) => void, onError: () => void) => () => void;
  /** Address of a server-made download of one service or all; without it the lines on screen are saved. */
  downloadUrl?: (service: string | null) => string;
};

/** The output of app `appId`'s containers. */
export function appLogFeed(appId: string): LogFeed {
  return {
    fileName: `${appId}-logs.txt`,
    load: (tail) => appsApi.logs(appId, tail),
    ...(canFollowLogs && {
      follow: (tail, onLine, onError) => followLogs(appId, tail, onLine, onError),
      downloadUrl: (service) => logsDownloadUrl(appId, service),
    }),
  };
}
