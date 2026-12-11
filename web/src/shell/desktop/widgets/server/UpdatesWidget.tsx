import { Download } from "@/design/icons";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { updatesApi } from "@/api/updates";
import { Button, ProgressBar } from "@/design";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { locale, t } from "@/i18n";
import { Widget } from "../Widget";
import { usePolled } from "./usePolled";
import styles from "./Server.module.css";

const published = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" });

/** The one line that says where the updater is. */
function headline(status: UpdateStatusDto): string {
  if (!status.enabled) return t("settings.update.off");
  switch (status.state) {
    case "checking":
      return t("settings.update.checking");
    case "downloading":
      return t("settings.update.downloading", { percent: Math.round((status.progress ?? 0) * 100) });
    case "installing":
      return t("settings.update.installing");
    default:
      return status.updateAvailable && status.latest ? t("settings.update.available", { version: status.latest.version }) : t("settings.update.upToDate");
  }
}

/** Whether a newer LarOS is out (and the download while it runs), with the version running now. */
export function UpdatesWidget() {
  const progress = useUpdateProgressActions();
  const { data } = usePolled("updates", updatesApi.status, 10 * 60_000);
  const latest = data?.updateAvailable ? data.latest : null;
  return (
    <Widget icon={Download} tone={latest ? "orange" : "blue"} title={t("widgets.updates")}>
      {data ? (
        <div className={`${styles.stack} ${styles.bottom}`}>
          <p className={styles.headline}>{headline(data)}</p>
          {data.state === "downloading" && <ProgressBar percent={(data.progress ?? 0) * 100} kind="accent" label={t("settings.update.progress")} />}
          <p className={styles.footnote}>
            {t("widgets.updates.running", { version: data.currentVersion })}
            {latest?.publishedAt ? ` · ${published.format(new Date(latest.publishedAt))}` : ""}
          </p>
          {progress?.hasAttempt && <Button size="sm" variant="plain" onClick={progress.show}>{t("updateProgress.view")}</Button>}
        </div>
      ) : (
        <p className={styles.big}>—</p>
      )}
    </Widget>
  );
}
