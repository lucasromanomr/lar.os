import { ExternalLink } from "@/design/icons";
import { useState } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Button, Ring } from "@/design";
import { t } from "@/i18n";
import { activeJob, percent, phaseKey } from "@/lib/appJobs/jobs";
import { JobProgress } from "@/lib/appJobs/JobProgress";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { appUrl } from "@/lib/appUrl";
import { useInstalled } from "./installed";
import { InstallDialog } from "./install/InstallDialog";
import styles from "./GetButton.module.css";

/** The store's main action: progress while a job runs, Open once installed, Get otherwise. */
export function GetButton({ app, size = "sm" }: { app: StoreAppSummaryDto; size?: "sm" | "md" | "lg" }) {
  const installed = useInstalled(app.id);
  const { jobs } = useAppEvents();
  const [asking, setAsking] = useState(false);
  const job = activeJob(jobs, app.id);
  if (job && size === "sm") {
    const phase = t(phaseKey(job.phase));
    return (
      <span className={styles.ring} title={phase}>
        <Ring percent={percent(job)} label={phase} size={26} thickness={3} color="var(--accent)" />
      </span>
    );
  }
  if (job) {
    return (
      <span className={styles.bar}>
        <JobProgress job={job} />
      </span>
    );
  }
  if (installed) {
    const url = appUrl(installed.webScheme, installed.webPort, installed.webPath, location.hostname);
    return (
      <Button size={size} variant="secondary" className={styles.action} disabled={!url} icon={<ExternalLink aria-hidden="true" />} onClick={() => url && window.open(url, "_blank", "noopener")}>
        {t("apps.store.open")}
      </Button>
    );
  }
  return (
    <>
      <Button size={size} variant="primary" className={styles.action} onClick={() => setAsking(true)}>
        {t("apps.store.get")}
      </Button>
      <InstallDialog storeId={app.id} name={app.name} open={asking} onOpenChange={setAsking} />
    </>
  );
}
