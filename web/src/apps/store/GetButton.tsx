import { Activity } from "@/design/icons";
import { useState } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Button, Spinner } from "@/design";
import { t } from "@/i18n";
import { isFinished, percent, phaseKey } from "@/lib/appJobs/jobs";
import { JobLogSheet } from "@/lib/appJobs/JobLogSheet";
import { useAppJob } from "@/lib/appJobs/useAppEvents";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import { InstalledButton } from "./InstalledButton";
import { useInstalled, useUpdate } from "./installed";
import { InstallDialog } from "./install/InstallDialog";
import styles from "./GetButton.module.css";

type Props = { app: StoreAppSummaryDto; size?: "sm" | "md" | "lg" };

/** Keep the same log sheet mounted while the app transitions from installing to installed. */
export function GetButton({ app, size = "sm" }: Props) {
  const [logJob, setLogJob] = useState<number | null>(null);
  return (
    <>
      <StoreAction app={app} size={size} onLog={setLogJob} />
      {logJob !== null && <JobLogSheet jobId={logJob} appName={app.name} open onOpenChange={(open) => !open && setLogJob(null)} />}
    </>
  );
}

/** The action tracks jobs started here or elsewhere. Busy apps always open their live log. */
function StoreAction({ app, size, onLog }: Required<Props> & { onLog: (id: number) => void }) {
  const installed = useInstalled(app.id);
  const update = useUpdate(app.id);
  useServerAddresses();
  const overview = useAppsOverview();
  const [asking, setAsking] = useState(false);
  const job = useAppJob(installed?.id ?? app.id);
  if (job && !isFinished(job.phase)) {
    const phase = t(phaseKey(job.phase));
    const progress = job.progress > 0 ? `${percent(job)}%` : undefined;
    if (size === "sm") {
      return (
        <Button size="sm" variant="secondary" className={styles.action} title={phase}
          aria-label={[phase, progress, t("apps.store.viewLog")].filter(Boolean).join(" · ")} onClick={() => onLog(job.id)}>
          {progress ?? <Spinner size={14} label={phase} />}
        </Button>
      );
    }
    return (
      <span className={styles.progress}>
        <span className={styles.phase} role="status">
          <span>{phase}</span>
          {progress && <span className={styles.percent}>{progress}</span>}
        </span>
        <Button size="sm" variant="plain" icon={<Activity aria-hidden="true" />} onClick={() => onLog(job.id)}>
          {t("apps.store.viewLog")}
        </Button>
      </span>
    );
  }
  // Do not offer Install between a successful install event and the fresh installed list.
  const changed = job?.phase === "done" && ((!installed && job.kind === "install") || (installed && job.kind === "remove"));
  if (!overview.data || (changed && (overview.refreshing || overview.failed))) {
    return overview.failed && !overview.refreshing
      ? <Button size={size} onClick={overview.reload}>{t("common.retry")}</Button>
      : <Spinner label={t("common.loading")} />;
  }
  if (installed) return <InstalledButton app={installed} update={update} size={size} onStarted={onLog} />;
  if (!app.runsHere) {
    return (
      <Button size={size} variant="secondary" className={styles.action} disabled title={t("apps.store.install.unsupported")}>
        {t("apps.store.otherArch")}
      </Button>
    );
  }
  const failed = job?.phase === "failed" && job.kind === "install";
  return (
    <>
      <Button size={size} variant="primary" className={styles.action} disabled={!overview.data.dockerAvailable}
        title={!overview.data.dockerAvailable ? t("installed.noDocker") : undefined} onClick={() => setAsking(true)}>
        {t(failed ? "common.retry" : "apps.store.get")}
      </Button>
      {failed && size !== "sm" && (
        <Button size="sm" variant="plain" icon={<Activity aria-hidden="true" />} onClick={() => onLog(job.id)}>
          {t("joblog.viewInstall")}
        </Button>
      )}
      {asking && <InstallDialog storeId={app.id} name={app.name} icon={app.icon || undefined} open onOpenChange={setAsking} onStarted={onLog} />}
    </>
  );
}
