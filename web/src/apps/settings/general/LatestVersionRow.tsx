import { type ReactNode, useState } from "react";
import { Download } from "@/design/icons";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { AppIcon, Button, ListRow, ProgressBar } from "@/design";
import { t } from "@/i18n";
import { useUpdateProgressActions } from "@/lib/updateProgress/context";
import { formatDateTime } from "../storage/format";
import styles from "./General.module.css";
import { ReleaseNotesDialog } from "./ReleaseNotesDialog";
import { headline, progressPercent } from "./updateLogic";

export type LatestVersionRowProps = {
  status: UpdateStatusDto;
  /** `"check"` or `"install"` while that press is being answered. */
  busy: string | null;
  onCheck: () => void;
  onInstall: () => void;
};

/** What the subtitle says: progress while working, otherwise when it was released or checked. */
function subtitleFor(status: UpdateStatusDto): ReactNode {
  switch (status.state) {
    case "checking":
      return t("settings.update.checking");
    case "downloading": {
      const percent = progressPercent(status);
      return (
        <span className={styles.progress}>
          {t("settings.update.downloading", { percent })}
          <ProgressBar kind="accent" percent={percent} label={t("settings.update.progress")} />
        </span>
      );
    }
    case "installing":
      return t("settings.update.installing");
    default:
      if (status.updateAvailable && status.latest?.publishedAt) return t("settings.update.published", { when: formatDateTime(status.latest.publishedAt) });
      return status.lastCheckedAt ? t("settings.update.checkedAt", { when: formatDateTime(status.lastCheckedAt) }) : null;
  }
}

/** The newest version of the channel, with "What's new", "Check now" and "Update now". */
export function LatestVersionRow({ status, busy, onCheck, onInstall }: LatestVersionRowProps) {
  const progress = useUpdateProgressActions();
  const [notesOpen, setNotesOpen] = useState(false);
  const { key, version } = headline(status);
  const working = progress?.running || busy !== null || status.state === "checking" || status.state === "downloading" || status.state === "installing";
  const trailing = (status.enabled || progress?.hasAttempt) && (
    <span className={styles.actions}>
      {status.enabled && status.latest && status.updateAvailable && <Button size="sm" variant="plain" onClick={() => setNotesOpen(true)}>{t("settings.update.whatsNew")}</Button>}
      {progress?.hasAttempt && <Button size="sm" variant="plain" onClick={progress.show}>{t("updateProgress.view")}</Button>}
      {status.enabled && <Button size="sm" disabled={working} onClick={onCheck}>{t("settings.update.checkNow")}</Button>}
      {status.enabled && status.updateAvailable && <Button size="sm" variant="primary" disabled={working} onClick={onInstall}>{t("settings.update.updateNow")}</Button>}
    </span>
  );
  return (
    <>
      <ListRow leading={<AppIcon icon={Download} tone="green" size={30} />} title={t(key, version ? { version } : undefined)} subtitle={subtitleFor(status)} trailing={trailing} />
      {status.latest && <ReleaseNotesDialog release={status.latest} open={notesOpen} onOpenChange={setNotesOpen} />}
    </>
  );
}
