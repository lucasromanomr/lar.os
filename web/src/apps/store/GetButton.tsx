import { ExternalLink } from "@/design/icons";
import { useState } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Button } from "@/design";
import { t } from "@/i18n";
import { activeJob } from "@/lib/appJobs/jobs";
import { JobProgress } from "@/lib/appJobs/JobProgress";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { appUrl } from "@/lib/appUrl";
import { useInstalled } from "./installed";
import { InstallDialog } from "./install/InstallDialog";

/** The store's main action: progress while a job runs, Open once installed, Get otherwise. */
export function GetButton({ app, size = "sm" }: { app: StoreAppSummaryDto; size?: "sm" | "md" | "lg" }) {
  const installed = useInstalled(app.id);
  const { jobs } = useAppEvents();
  const [asking, setAsking] = useState(false);
  const job = activeJob(jobs, app.id);
  if (job) return <JobProgress job={job} compact={size === "sm"} />;
  if (installed) {
    const url = appUrl(installed.webPort, installed.webPath, location.hostname);
    return (
      <Button size={size} variant="secondary" disabled={!url} icon={<ExternalLink aria-hidden="true" />} onClick={() => url && window.open(url, "_blank", "noopener")}>
        {t("apps.store.open")}
      </Button>
    );
  }
  return (
    <>
      <Button size={size} variant="primary" onClick={() => setAsking(true)}>
        {t("apps.store.get")}
      </Button>
      <InstallDialog storeId={app.id} name={app.name} open={asking} onOpenChange={setAsking} />
    </>
  );
}
