import { ExternalLink, RefreshCw } from "@/design/icons";
import { useState } from "react";
import type { AppDto } from "@/api/apps";
import { jobsApi, type AppUpdateDto } from "@/api/appJobs";
import { Button } from "@/design";
import { t } from "@/i18n";
import { openAppSettings } from "../installed/openAppSettings";
import { appAddress } from "@/lib/serverUrl/serverAddresses";
import styles from "./GetButton.module.css";

type Props = { app: AppDto; update: AppUpdateDto | undefined; size: "sm" | "md" | "lg"; onStarted: (jobId: number) => void };

/**
 * The action of an installed app: Update when something newer waits, Open otherwise. An update
 * that asks for new permissions opens the app's page, where they are reviewed and allowed.
 */
export function InstalledButton({ app, update, size, onStarted }: Props) {
  const [busy, setBusy] = useState(false);
  if (update) {
    const start = () => {
      if (update.approvalRequired) return openAppSettings(app.id);
      setBusy(true);
      jobsApi.update(app.id).then(
        (ticket) => onStarted(ticket.jobId),
        () => setBusy(false),
      );
    };
    return (
      <Button size={size} variant="primary" className={styles.action} disabled={busy} icon={<RefreshCw aria-hidden="true" />} onClick={start}>
        {t("apps.store.update")}
      </Button>
    );
  }
  const url = appAddress(app);
  return (
    <Button size={size} variant="secondary" className={styles.action} disabled={!url} icon={<ExternalLink aria-hidden="true" />} onClick={() => url && window.open(url, "_blank", "noopener")}>
      {t("apps.store.open")}
    </Button>
  );
}
