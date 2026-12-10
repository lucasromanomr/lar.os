import { Activity, ExternalLink } from "@/design/icons";
import { useState } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Button, Ring } from "@/design";
import { t } from "@/i18n";
import { activeJob, percent, phaseKey } from "@/lib/appJobs/jobs";
import { JobLogSheet } from "@/lib/appJobs/JobLogSheet";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { appAddress, useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import { useInstalled } from "./installed";
import { InstallDialog } from "./install/InstallDialog";
import styles from "./GetButton.module.css";

/**
 * The store's main action: progress while a job runs (with a link to its live log on the app's
 * page), Open once installed, Get otherwise. Starting an install opens its log right away.
 */
export function GetButton({ app, size = "sm" }: { app: StoreAppSummaryDto; size?: "sm" | "md" | "lg" }) {
  const installed = useInstalled(app.id);
  useServerAddresses();
  const { jobs } = useAppEvents();
  const [asking, setAsking] = useState(false);
  const [logJob, setLogJob] = useState<number | null>(null);
  const job = activeJob(jobs, app.id);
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
    const url = appAddress(installed);
    return (
      <>
        <Button size={size} variant="secondary" className={styles.action} disabled={!url} icon={<ExternalLink aria-hidden="true" />} onClick={() => url && window.open(url, "_blank", "noopener")}>
          {t("apps.store.open")}
        </Button>
        {log}
      </>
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
