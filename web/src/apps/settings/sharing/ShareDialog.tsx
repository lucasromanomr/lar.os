import { type FormEvent, useState } from "react";
import type { ShareDto } from "@/api/generated/ShareDto";
import { Button, Dialog, TextField, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { type FormErrors, type ShareForm, emptyForm, formFromShare, validateShare } from "./shareForm";
import styles from "./Sharing.module.css";

type Props = {
  /** The share to edit, or `null` for a new one. */
  share: ShareDto | null;
  /** Names already in use by other shares and the Time Machine destination. */
  taken: readonly string[];
  currentUser: string | null;
  onCancel: () => void;
  /** Saves and answers `null`, or the key of the server's refusal. */
  onSave: (form: ShareForm) => Promise<MessageKey | null>;
};

/** Create or edit a share: name, folder, read-only, guest access and allowed users. */
export function ShareDialog({ share, taken, currentUser, onCancel, onSave }: Props) {
  const [form, setForm] = useState<ShareForm>(share ? formFromShare(share) : emptyForm(currentUser));
  const [errors, setErrors] = useState<FormErrors>({});
  const [serverError, setServerError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);
  const set = (patch: Partial<ShareForm>) => setForm((prev) => ({ ...prev, ...patch }));
  const err = (key: MessageKey | undefined) => (key ? t(key) : undefined);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const found = validateShare(form, taken);
    setErrors(found);
    if (Object.keys(found).length > 0) return;
    setSaving(true);
    const failure = await onSave(form);
    setSaving(false);
    setServerError(failure);
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onCancel()}
      title={share ? t("settings.sharing.editTitle", { name: share.name }) : t("settings.sharing.addTitle")}
      actions={
        <>
          <Button onClick={onCancel}>{t("settings.sharing.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-share-form" disabled={saving}>{t("settings.sharing.save")}</Button>
        </>
      }
    >
      <form id="lar-share-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={t("settings.sharing.name")} value={form.name} autoFocus autoComplete="off"
          onChange={(e) => set({ name: e.currentTarget.value })} error={err(errors.name)} />
        <TextField label={t("settings.sharing.folder")} value={form.path} placeholder="Media/Movies" autoComplete="off"
          onChange={(e) => set({ path: e.currentTarget.value })} error={err(errors.path)} />
        <p className={styles.note}>{t("settings.sharing.folderHint")}</p>
        <label className={styles.switchRow}>
          {t("settings.sharing.readOnly")}
          <Toggle label={t("settings.sharing.readOnly")} checked={form.readOnly} onChange={(readOnly) => set({ readOnly })} />
        </label>
        <label className={styles.switchRow}>
          {t("settings.sharing.guest")}
          <Toggle label={t("settings.sharing.guest")} checked={form.guestAccess} onChange={(guestAccess) => set({ guestAccess })} />
        </label>
        <p className={styles.note}>{t("settings.sharing.guestHint")}</p>
        <TextField label={t("settings.sharing.users")} value={form.users} autoComplete="off" autoCapitalize="none"
          onChange={(e) => set({ users: e.currentTarget.value })} error={err(errors.users)} />
        <p className={styles.note}>{t("settings.sharing.usersHint")}</p>
        {serverError && <p className={styles.error} role="alert">{t(serverError)}</p>}
      </form>
    </Dialog>
  );
}
