import { unavailablePublicApp } from "@/lib/PublicAppNotice";
import { ExternalLink, RefreshCw } from "@/design/icons";
import { useState } from "react";
import type { AppDto } from "@/api/apps";
import { jobsApi, type AppUpdateDto } from "@/api/appJobs";
import { Button } from "@/design";
import { t } from "@/i18n";
import { openAppSettings } from "../installed/openAppSettings";
import { appPage, openAppPage } from "@/lib/appMenu";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import styles from "./GetButton.module.css";

type Props = { app: AppDto; update: AppUpdateDto | undefined; size: "sm" | "md" | "lg"; onStarted: (jobId: number) => void };

/**
 * The action of an installed app: Update when something newer waits, Open otherwise. An update
 * that asks for new permissions opens the app's page, where they are reviewed and allowed.
 */
export function InstalledButton({ app, update, size, onStarted }: Props) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  if (update) {
    const start = () => {
      if (update.approvalRequired) return openAppSettings(app.id);
      setFailed(false);
      setBusy(true);
      jobsApi.update(app.id).then(
        (ticket) => {
          noteStarted(queuedJob(ticket, "update", app));
          onStarted(ticket.jobId);
          setBusy(false);
        },
        () => (setBusy(false), setFailed(true)),
      );
    };
    return (
      <>
        <Button size={size} variant="primary" className={styles.action} disabled={busy} title={failed ? t("installed.actionFailed") : undefined} icon={<RefreshCw aria-hidden="true" />} onClick={start}>
          {t(failed ? "common.retry" : "apps.store.update")}
        </Button>
        {failed && <span role="alert" className="sr-only">{t("installed.actionFailed")}</span>}
      </>
    );
  }
  if (app.presence === "unavailable" && !unavailablePublicApp(app)) {
    return (
      <Button size={size} className={styles.action} title={t("apps.store.readiness.delayed")} onClick={() => openAppSettings(app.id)}>
        {t("apps.store.readiness.inspect")}
      </Button>
    );
  }
  if (!appPage(app) && !unavailablePublicApp(app)) {
    return <Button size={size} className={styles.action} onClick={() => openAppSettings(app.id)}>{t("apps.store.manage")}</Button>;
  }
  return (
    <Button size={size} variant="secondary" className={styles.action} icon={<ExternalLink aria-hidden="true" />} onClick={() => openAppPage(app)}>
      {t("apps.store.open")}
    </Button>
  );
}
