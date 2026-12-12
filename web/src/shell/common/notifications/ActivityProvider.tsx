import { type ReactNode, useState } from "react";
import type { JobDto } from "@/api/appJobs";
import { JobLogSheet } from "@/lib/appJobs/JobLogSheet";
import { ActivityBanner } from "./ActivityBanner";
import { ActivityContext } from "./context";
import { useAppBadge } from "./useAppBadge";
import { useNotifications } from "./useNotifications";

/** One admin session owns the center, banners and log, including across layout changes. */
export function ActivityProvider({ children }: { children: ReactNode }) {
  const model = useNotifications();
  useAppBadge(model.page?.unread ?? 0);
  const [log, setLog] = useState<JobDto | null>(null);
  return (
    <ActivityContext value={{ model, viewLog: setLog }}>
      {children}
      <ActivityBanner />
      {log && <JobLogSheet jobId={log.id} appName={log.appName} open onOpenChange={(open) => !open && setLog(null)} />}
    </ActivityContext>
  );
}
