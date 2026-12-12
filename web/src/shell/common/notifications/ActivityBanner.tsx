import { useState } from "react";
import { Toast } from "radix-ui";
import { cx, IconButton } from "@/design";
import { X } from "@/design/icons";
import { isMessageKey, t } from "@/i18n";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { ActivityRow, JobRow } from "./ActivityRow";
import { useActivityCenter } from "./context";
import { camelCode, notificationText } from "./notificationText";
import { type Activity, useActivity } from "./useActivity";
import styles from "./Activity.module.css";

export function ActivityBanner() {
  const activity = useActivity();
  const [hidden, hide] = useState<string | null>(null);
  return (
    <Toast.Provider label={t("activity.title")} swipeDirection="up" duration={6000}>
      {activity && (
        <Toast.Root
          key={activity.key} type="background" className={cx(styles.banner, "material-thick sq")}
          open={hidden !== activity.key} onOpenChange={(open) => !open && hide(activity.key)}
        >
          <BannerContent activity={activity} onView={() => hide(activity.key)} />
          <Toast.Close asChild>
            <IconButton size="sm" variant="ghost" label={t("activity.hide")}><X aria-hidden="true" /></IconButton>
          </Toast.Close>
        </Toast.Root>
      )}
      <Toast.Viewport label={t("activity.title")} className={styles.viewport} />
    </Toast.Provider>
  );
}

function BannerContent({ activity, onView }: { activity: Activity; onView: () => void }) {
  const { viewLog } = useActivityCenter();
  const update = useUpdateProgressActions();
  const { jobs } = useAppEvents();
  if (activity.type === "alert") {
    const { item } = activity;
    const title = isMessageKey(`notifications.event.${camelCode(item.code)}.title`) ? notificationText(item).title : t("activity.new");
    const state = item.level === "critical" ? "error" : item.level === "warning" ? "warning" : "info";
    return <ActivityRow state={state} title={title} subtitle={t("notifications.title")} />;
  }
  if (activity.type === "update") {
    const { outcome } = activity;
    const subtitle = {
      running: t("presence.updating"),
      succeeded: t("activity.updateDone"),
      failed: t("updateProgress.failed"),
      rolled_back: t("activity.updateRestored"),
    }[outcome];
    return (
      <ActivityRow
        title={t("updateProgress.title")} subtitle={subtitle}
        state={outcome === "running" ? "running" : outcome === "succeeded" ? "success" : "error"}
        onView={() => { onView(); update?.show(); }}
      />
    );
  }
  const live = jobs.get(activity.job.appId);
  const job = live?.id === activity.job.id ? live : activity.job;
  return <JobRow job={job} onView={() => { onView(); viewLog(job); }} />;
}
