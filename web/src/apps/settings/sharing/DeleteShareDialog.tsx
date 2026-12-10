import { useState } from "react";
import type { ShareDto } from "@/api/generated/ShareDto";
import { Button, Dialog } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Sharing.module.css";

type Props = { share: ShareDto; onCancel: () => void; onDelete: () => Promise<MessageKey | null> };

/** Asks before removing a share; the folder and its files stay. */
export function DeleteShareDialog({ share, onCancel, onDelete }: Props) {
  const [error, setError] = useState<MessageKey | null>(null);
  const [busy, setBusy] = useState(false);
  const confirm = async () => {
    setBusy(true);
    setError(await onDelete());
    setBusy(false);
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onCancel()}
      title={t("settings.sharing.deleteTitle", { name: share.name })}
      description={t("settings.sharing.deleteHint")}
      actions={
        <>
          <Button onClick={onCancel}>{t("settings.sharing.cancel")}</Button>
          <Button variant="danger" disabled={busy} onClick={() => void confirm()}>{t("settings.sharing.delete")}</Button>
        </>
      }
    >
      {error && <p className={styles.error} role="alert">{t(error)}</p>}
    </Dialog>
  );
}
