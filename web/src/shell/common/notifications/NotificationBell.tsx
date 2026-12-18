import { BellRing } from "@/design/icons";
import { Popover } from "radix-ui";
import { useState } from "react";
import { requestOpenApp } from "@/apps/openRequests";
import { openSettingsPage } from "@/apps/settings/navigation";
import { cx } from "@/design";
import { t } from "@/i18n";
import { useNow } from "../useNow";
import { NotificationList } from "./NotificationList";
import { isFinished } from "@/lib/appJobs/jobs";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { ActivityRow, JobRow } from "./ActivityRow";
import { useActivityCenter } from "./context";
import styles from "./Notifications.module.css";

type Props = {
  /** The look of the trigger, from the place it sits in (a pill or the home header). */
  className?: string;
  side?: "top" | "bottom";
};

/** Bell with the unread count; opens the notification center in a popover. */
export function NotificationBell({ className, side = "bottom" }: Props) {
  const { model } = useActivityCenter();
  const [open, setOpen] = useState(false);
  const unread = model.page?.unread ?? 0;
  const label = unread > 0 ? t("notifications.openUnread", { count: unread }) : t("notifications.open");
  const onOpenChange = (next: boolean) => {
    setOpen(next);
    if (next) void model.refresh();
  };
  const toSettings = () => {
    setOpen(false);
    openSettingsPage("notifications");
    requestOpenApp("settings");
  };
  return (
    <Popover.Root open={open} onOpenChange={onOpenChange}>
      <Popover.Trigger asChild>
        <button type="button" className={cx(className, styles.bell)} aria-label={label} title={label}>
          <BellRing aria-hidden="true" />
          {unread > 0 && <span className={styles.count} aria-hidden="true">{unread > 99 ? "99+" : unread}</span>}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content side={side} align="end" sideOffset={12} collisionPadding={12} className={cx(styles.popover, "material-thick sq")}>
          <Center onSettings={toSettings} close={() => setOpen(false)} />
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** Read live progress only while the center is visible. */
function Center({ onSettings, close }: { onSettings: () => void; close: () => void }) {
  const now = useNow();
  const { model, viewLog } = useActivityCenter();
  const { jobs } = useAppEvents();
  const update = useUpdateProgressActions();
  const running = [...jobs.values()].filter((job) => !isFinished(job.phase));
  const tasks = (running.length > 0 || update?.running) && (
    <section className={styles.running}>
      <h3>{t("activity.inProgress")}</h3>
      {update?.running && (
        <ActivityRow state="running" title={t("updateProgress.title")} subtitle={t("presence.updating")} onView={() => { close(); update.show(); }} />
      )}
      {running.map((job) => <JobRow key={job.id} job={job} onView={() => { close(); viewLog(job); }} />)}
    </section>
  );
  return <NotificationList model={model} now={now.getTime()} onSettings={onSettings} onOpened={close} tasks={tasks} />;
}
