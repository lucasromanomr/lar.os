import { useState } from "react";
import type { PlanDto } from "@/api/generated/PlanDto";
import { Button, Dialog } from "@/design";
import { locale, t } from "@/i18n";
import { formatWhen, subjectLabel } from "./backupText";
import type { RestoreChoice } from "./SnapshotList";
import styles from "./Backups.module.css";

type ConfirmProps = {
  title: string;
  description: string;
  confirm: string;
  danger?: boolean;
  onCancel: () => void;
  /** Answers `null` when done, or the refusal as text. */
  onConfirm: () => Promise<string | null>;
};

/** A yes/no question with the server's refusal shown in place. */
function Confirm({ title, description, confirm, danger, onCancel, onConfirm }: ConfirmProps) {
  const [error, setError] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  const go = async () => {
    setWorking(true);
    setError(await onConfirm());
    setWorking(false);
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={title} description={description}
      actions={<>
        <Button onClick={onCancel}>{t("common.cancel")}</Button>
        <Button variant={danger ? "danger" : "primary"} disabled={working} onClick={() => void go()}>{confirm}</Button>
      </>}>
      {error && <p className={styles.error} role="alert">{error}</p>}
    </Dialog>
  );
}

/** Restoring a copy: into a new folder, or an app back to it (its current data kept aside). */
export function RestoreDialog({ choice, appNames, onCancel, onConfirm }: {
  choice: RestoreChoice;
  appNames: ReadonlyMap<string, string>;
  onCancel: () => void;
  onConfirm: () => Promise<string | null>;
}) {
  const vars = { name: subjectLabel(choice.snapshot.subject, appNames), when: formatWhen(choice.snapshot.time, locale) };
  const inPlace = choice.to === "app";
  return (
    <Confirm danger={inPlace} onCancel={onCancel} onConfirm={onConfirm}
      title={t(inPlace ? "settings.backups.restore.appTitle" : "settings.backups.restore.folderTitle", vars)}
      description={t(inPlace ? "settings.backups.restore.appHint" : "settings.backups.restore.folderHint", vars)}
      confirm={t("settings.backups.restore.confirm")} />
  );
}

/** Forgetting a plan; its copies stay in the folder. */
export function DeletePlanDialog({ plan, onCancel, onConfirm }: {
  plan: PlanDto;
  onCancel: () => void;
  onConfirm: () => Promise<string | null>;
}) {
  return (
    <Confirm danger onCancel={onCancel} onConfirm={onConfirm}
      title={t("settings.backups.deleteTitle", { name: plan.settings.name })}
      description={t("settings.backups.deleteHint", { folder: plan.folder })} confirm={t("settings.backups.delete")} />
  );
}
