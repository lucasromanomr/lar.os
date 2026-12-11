import { type FormEvent, useState } from "react";
import { accountApi } from "@/api/account";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { type PasswordForm, passwordFormError } from "./passwordRules";
import styles from "./Account.module.css";

const EMPTY: PasswordForm = { current: "", next: "", repeat: "" };

/** Asks for the current password and a new one twice; on success the other sessions end. */
export function PasswordDialog({ username, onClose, onChanged }: { username: string; onClose: () => void; onChanged: () => void }) {
  const [form, setForm] = useState(EMPTY);
  const [tried, setTried] = useState(false);
  const action = useAction();
  const problem = passwordFormError(form);
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    setTried(true);
    if (problem) return;
    void action.run("password", () => accountApi.changePassword({ currentPassword: form.current, newPassword: form.next })).then((ok) => ok && onChanged());
  };
  const field = (key: keyof PasswordForm, label: string, autoComplete: string) => (
    <TextField label={label} type="password" autoComplete={autoComplete} value={form[key]}
      onChange={(e) => setForm({ ...form, [key]: e.target.value })} />
  );
  const message = action.error ?? (tried && problem ? t(problem) : null);
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.account.password.change")}
      description={t("settings.account.password.dialogHint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={action.busy !== null} onClick={() => submit()}>{t("settings.account.password.save")}</Button>
      </>}>
      <form className={styles.form} onSubmit={submit}>
        {/* Lets password managers tie the new password to this account. */}
        <input type="text" name="username" autoComplete="username" aria-label={t("settings.account.name")} value={username} hidden readOnly />
        {field("current", t("settings.account.password.current"), "current-password")}
        {field("next", t("settings.account.password.new"), "new-password")}
        {field("repeat", t("settings.account.password.repeat"), "new-password")}
        {message && <p role="alert" className={styles.error}>{message}</p>}
        <button type="submit" aria-label={t("settings.account.password.save")} hidden />
      </form>
    </Dialog>
  );
}
