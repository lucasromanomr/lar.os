import { Activity } from "@/design/icons";
import { useState } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Button, Ring } from "@/design";
import { t } from "@/i18n";
import { activeJob, percent, phaseKey } from "@/lib/appJobs/jobs";
import { JobLogSheet } from "@/lib/appJobs/JobLogSheet";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import { InstalledButton } from "./InstalledButton";
import { useInstalled, useUpdate } from "./installed";
import { InstallDialog } from "./install/InstallDialog";
import styles from "./GetButton.module.css";

/**
 * The store's main action: progress while a job runs (with a link to its live log on the app's
 * page), Update or Open once installed, Get otherwise, and a disabled pill for apps made for
 * another processor. Starting an install or update opens its log right away.
 */
export function GetButton({ app, size = "sm" }: { app: StoreAppSummaryDto; size?: "sm" | "md" | "lg" }) {
  const installed = useInstalled(app.id);
  const update = useUpdate(app.id);
  useServerAddresses();
  const { jobs } = useAppEvents();
  const [asking, setAsking] = useState(false);
  const [logJob, setLogJob] = useState<number | null>(null);
  const job = activeJob(jobs, installed?.id ?? app.id);
  const log = logJob !== null && <JobLogSheet jobId={logJob} appName={app.name} open onOpenChange={(open) => !open && setLogJob(null)} />;
  if (job) {
    const phase = t(phaseKey(job.phase));
    const ring = <Ring percent={percent(job)} label={phase} size={size === "sm" ? 26 : 34} thickness={3} color="var(--accent)" />;
    if (size === "sm") {
      return (
        <span className={styles.ring} title={phase}>
          {ring}
          {log}
        </span>
      );
    }
    return (
      <span className={styles.progress}>
        {ring}
        <span className={styles.phase}>
          <span>{phase}</span>
          <span className={styles.percent}>{percent(job)}%</span>
        </span>
        <Button size="sm" variant="plain" icon={<Activity aria-hidden="true" />} onClick={() => setLogJob(job.id)}>
          {t("apps.store.viewLog")}
        </Button>
        {log}
      </span>
    );
  }
  if (installed) {
    return (
      <>
        <InstalledButton app={installed} update={update} size={size} onStarted={setLogJob} />
        {log}
      </>
    );
  }
  if (!app.runsHere) {
    return (
      <Button size={size} variant="secondary" className={styles.action} disabled title={t("apps.store.install.unsupported")}>
        {t("apps.store.otherArch")}
      </Button>
    );
  }
  return (
    <>
      <Button size={size} variant="primary" className={styles.action} onClick={() => setAsking(true)}>
        {t("apps.store.get")}
      </Button>
      <InstallDialog storeId={app.id} name={app.name} icon={app.icon || undefined} open={asking} onOpenChange={setAsking} onStarted={setLogJob} />
      {log}
    </>
  );
}
