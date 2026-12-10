import { type FormEvent, useState } from "react";
import { Button, Dialog, TextField } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { smbPasswordProblem } from "./shareForm";
import styles from "./Sharing.module.css";

type Props = { username: string; onClose: () => void; onSave: (password: string) => Promise<MessageKey | null> };

/** Sets the password the user types on other computers to open the shares. */
export function PasswordDialog({ username, onClose, onSave }: Props) {
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const problem = smbPasswordProblem(password, repeat);
    setError(problem);
    if (problem) return;
    setSaving(true);
    const failure = await onSave(password);
    setSaving(false);
    if (failure) setError(failure);
    else onClose();
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("settings.sharing.password.title", { user: username })}
      description={t("settings.sharing.password.hint")}
      actions={
        <>
          <Button onClick={onClose}>{t("settings.sharing.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-smb-password" disabled={saving}>{t("settings.sharing.save")}</Button>
        </>
      }
    >
      <form id="lar-smb-password" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <input type="text" name="username" autoComplete="username" value={username} readOnly hidden />
        <TextField label={t("settings.sharing.password.new")} type="password" autoComplete="new-password" autoFocus
          value={password} onChange={(e) => setPassword(e.currentTarget.value)} />
        <TextField label={t("settings.sharing.password.repeat")} type="password" autoComplete="new-password"
          value={repeat} onChange={(e) => setRepeat(e.currentTarget.value)} />
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
