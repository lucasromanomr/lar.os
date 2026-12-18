import { openSettingsPage } from "@/apps/settings/navigation";
import { requestOpenApp } from "@/apps/openRequests";
import { useState } from "react";
import { Toast } from "radix-ui";
import { cx, IconButton } from "@/design";
import { X } from "@/design/icons";
import { isMessageKey, t } from "@/i18n";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { ActivityRow, JobRow } from "./ActivityRow";
import { useActivityCenter } from "./context";
import { notificationTarget, openTarget } from "./notificationAction";
import { camelCode, notificationText } from "./notificationText";
import { type Activity, useActivity } from "./useActivity";
import { useUpdateOffer } from "./useUpdateOffer";
import styles from "./Activity.module.css";

export function ActivityBanner() {
  const activity = useActivity();
  const offer = useUpdateOffer();
  const update = useUpdateProgressActions();
  const [hidden, hide] = useState<string | null>(null);
  const [dismissedOffers, setDismissedOffers] = useState<ReadonlySet<string>>(() => new Set());
  const current = activity?.key !== hidden ? activity : null;
  const version = offer && !dismissedOffers.has(offer) && !update?.running && !update?.open ? offer : null;
  const displayed = current ?? (version ? null : activity);
  if (!displayed && !version) return null;

  function dismiss() {
    if (current) hide(current.key);
    else if (version) setDismissedOffers((previous) => new Set(previous).add(version));
  }

  function openUpdateSettings() {
    dismiss();
    openSettingsPage("updates");
    requestOpenApp("settings");
  }
  return (
    <Toast.Root
      key={displayed?.key ?? `offer-${version}`} type="background" className={cx(styles.banner, "material-thick sq")}
      open={Boolean(current || version)} duration={displayed ? undefined : 15_000}
      onOpenChange={(open) => !open && dismiss()}
    >
      {displayed ? <BannerContent activity={displayed} onView={dismiss} /> : (
        <ActivityRow state="info" title={t("settings.version", { version: version ?? "" })}
          subtitle={t("activity.updateAvailable")} onView={openUpdateSettings} />
      )}
      <Toast.Close asChild>
        <IconButton size="sm" variant="ghost" label={t("activity.hide")}><X aria-hidden="true" /></IconButton>
      </Toast.Close>
    </Toast.Root>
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
    const target = notificationTarget(item);
    const open = target ? () => { onView(); openTarget(target); } : undefined;
    return <ActivityRow state={state} title={title} subtitle={t("notifications.title")} onView={open} />;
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
