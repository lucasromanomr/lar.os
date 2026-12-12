import { type FormEvent, useState } from "react";
import { backupsApi } from "@/api/backups";
import type { SnapshotDto } from "@/api/generated/SnapshotDto";
import { AppIcon, Button, Dialog, ListGroup, ListRow, TextField } from "@/design";
import { History } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatWhen, subjectLabel } from "./backupText";
import { refusal } from "./useBackups";
import styles from "./Backups.module.css";

type Props = {
  available: boolean;
  busy: boolean;
  appNames: ReadonlyMap<string, string>;
  onStarted: () => void;
};

/** Opens a repository for recovery without registering a backup plan. */
export function RecoveryGroup({ available, busy, appNames, onStarted }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <ListGroup anchor="settings.backups.recovery.title">
      <ListRow leading={<AppIcon icon={History} tone="blue" size={30} />}
        title={t("settings.backups.recovery.title")} subtitle={t("settings.backups.recovery.subtitle")}
        trailing={<Button disabled={!available || busy} onClick={() => setOpen(true)}>
          {t("settings.backups.recovery.open")}
        </Button>} />
      {open && <RecoveryDialog appNames={appNames} onCancel={() => setOpen(false)}
        onStarted={() => { setOpen(false); onStarted(); }} />}
    </ListGroup>
  );
}

function RecoveryDialog({ appNames, onCancel, onStarted }: Pick<Props, "appNames" | "onStarted"> & {
  onCancel: () => void;
}) {
  const [folder, setFolder] = useState("");
  const [password, setPassword] = useState("");
  const [copies, setCopies] = useState<SnapshotDto[] | null>(null);
  const [selected, setSelected] = useState<SnapshotDto | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const act = async (event: FormEvent) => {
    event.preventDefault();
    setWorking(true);
    setError(null);
    try {
      const repository = { folder: folder.trim(), password };
      if (selected) {
        await backupsApi.recover(repository, selected.id);
        onStarted();
      } else {
        setCopies(await backupsApi.recoveryCopies(repository));
      }
    } catch (cause) {
      setError(refusal(cause));
    } finally {
      setWorking(false);
    }
  };

  const back = () => {
    setError(null);
    if (selected) setSelected(null);
    else setCopies(null);
  };
  const selectedName = selected && subjectLabel(selected.subject, appNames);
  const settings = selected?.subject.kind === "system";
  return (
    <Dialog open onOpenChange={(next) => !next && onCancel()} title={t("settings.backups.recovery.title")}
      description={t("settings.backups.recovery.repositoryHint")}
      actions={<>
        <Button onClick={copies ? back : onCancel} disabled={working}>
          {t(copies ? "common.back" : "common.cancel")}
        </Button>
        {(!copies || selected) && (
          <Button variant="primary" type="submit" form="lar-backup-recovery" disabled={working}>
            {t(!selected ? "settings.backups.recovery.list" : settings
              ? "settings.backups.recovery.prepare" : "settings.backups.restore.confirm")}
          </Button>
        )}
      </>}>
      <form id="lar-backup-recovery" className={styles.form} onSubmit={(event) => void act(event)}>
        {!copies && <>
          <TextField label={t("settings.backups.form.folder")} placeholder="Volumes/Backup/LarOS"
            autoComplete="off" autoFocus required value={folder} onChange={(e) => setFolder(e.currentTarget.value)} />
          <TextField label={t("settings.backups.form.password")} type="password" required
            autoComplete="off" value={password} onChange={(e) => setPassword(e.currentTarget.value)} />
        </>}
        {copies && !selected && (
          copies.length > 0 ? (
            <ListGroup title={t("settings.backups.recovery.copies")}>
              {copies.map((copy) => (
                <ListRow key={copy.id} title={subjectLabel(copy.subject, appNames)}
                  subtitle={formatWhen(copy.time, locale)} onClick={() => setSelected(copy)} />
              ))}
            </ListGroup>
          ) : <p className={styles.note}>{t("settings.backups.recovery.empty")}</p>
        )}
        {selected && <>
          <strong>{selectedName} · {formatWhen(selected.time, locale)}</strong>
          <p className={styles.note}>
            {t(settings ? "settings.backups.recovery.prepareHint" : "settings.backups.recovery.folderHint")}
          </p>
        </>}
        {error && <p className={styles.error} role="alert">{error}</p>}
      </form>
    </Dialog>
  );
}
