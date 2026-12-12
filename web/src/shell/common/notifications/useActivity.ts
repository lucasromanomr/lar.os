import { useEffect, useRef, useState } from "react";
import type { JobDto } from "@/api/appJobs";
import type { NotificationDto } from "@/api/generated/NotificationDto";
import type { UpdateOutcomeDto } from "@/api/generated/UpdateOutcomeDto";
import { snapshot, subscribe } from "@/lib/appJobs/appEvents";
import { isFinished } from "@/lib/appJobs/jobs";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { useActivityCenter } from "./context";

export type Activity =
  | { type: "job"; key: string; job: JobDto }
  | { type: "alert"; key: string; item: NotificationDto }
  | { type: "update"; key: string; outcome: UpdateOutcomeDto };

/** Observe the shared store directly so a ticket and its result in one render still count. */
function watchJobs(announce: (next: Activity) => void, refresh: () => Promise<void>) {
  const seen = new Map<string, { id: number; finished: boolean }>();
  let refreshTimer: ReturnType<typeof setTimeout> | undefined;
  function sync() {
    for (const job of snapshot().jobs.values()) {
      const before = seen.get(job.appId);
      const finished = isFinished(job.phase);
      if (before && (before.id > job.id || (before.id === job.id && (before.finished || !finished)))) continue;
      seen.set(job.appId, { id: job.id, finished });
      if (finished) {
        // A reconnect also lists completed jobs from before the session.
        if (before?.id !== job.id) continue;
        // The server writes history asynchronously. Coalesce jobs that finish together.
        clearTimeout(refreshTimer);
        refreshTimer = setTimeout(() => {
          if (!document.hidden) void refresh();
        }, 600);
      }
      if (!document.hidden) announce({ type: "job", key: `job-${job.id}-${finished}`, job });
    }
  }
  const stop = subscribe(sync);
  sync();
  return () => {
    clearTimeout(refreshTimer);
    stop();
  };
}

/** Only new events replace a banner. Progress itself never restarts the dismissal timer. */
export function useActivity() {
  const { model: { page, refresh } } = useActivityCenter();
  const [activity, announce] = useState<Activity | null>(null);
  const lastId = useRef<number | null>(null);
  const update = useUpdateProgressActions();
  const [previousUpdate, rememberUpdate] = useState(update);
  useEffect(() => watchJobs(announce, refresh), [refresh]);

  useEffect(() => {
    if (!page) return;
    const previous = lastId.current;
    lastId.current = Math.max(previous ?? 0, ...page.items.map((n) => n.id));
    if (previous === null || document.hidden) return;
    // App jobs have their own live feed. The center remains their only history.
    const item = page.items.find((n) => n.id > previous && !n.read && !n.code.startsWith("app_job_"));
    if (item) announce({ type: "alert", key: `alert-${item.id}`, item });
  }, [page]);

  // Only announce an update after its progress sheet has moved into the background.
  if (previousUpdate !== update) {
    rememberUpdate(update);
    const tracking = previousUpdate?.outcome === "running" && !previousUpdate.open && previousUpdate.startedAt === update?.startedAt;
    if (!update?.startedAt || !update.outcome || update.open) {
      if (activity?.type === "update") announce(null);
    } else if ((update.outcome === "running" || tracking) && !document.hidden) {
      announce({ type: "update", key: `update-${update.startedAt}-${update.outcome}`, outcome: update.outcome });
    }
  }
  return activity;
}
