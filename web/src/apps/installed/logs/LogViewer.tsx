import { useMemo } from "react";
import { appLogFeed } from "./logFeed";
import { LogFeedViewer } from "./LogFeedViewer";

/** The app's container output in the shared viewer. */
export function LogViewer({ appId }: { appId: string }) {
  const feed = useMemo(() => appLogFeed(appId), [appId]);
  return <LogFeedViewer key={appId} feed={feed} />;
}
