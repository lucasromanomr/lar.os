import { type FormEvent, useState } from "react";
import type { UserDto } from "@/api/generated/UserDto";
import { usersApi } from "@/api/users";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { shownName } from "../account/profileText";
import { useAction } from "../useAction";
import styles from "../account/Account.module.css";

/** Sets a new password for someone who forgot theirs; their browsers are signed out. */
export function ResetPasswordDialog({ user, onClose }: { user: UserDto; onClose: () => void }) {
  const [password, setPassword] = useState("");
  const action = useAction();
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    void action.run("reset", () => usersApi.resetPassword(user.id, password)).then((ok) => ok && onClose());
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.users.reset.title", { name: shownName(user) })}
      description={t("settings.users.reset.hint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={action.busy !== null || !password} onClick={() => submit()}>{t("settings.users.reset.confirm")}</Button>
      </>}>
      <form className={styles.form} onSubmit={submit}>
        <input type="text" name="username" autoComplete="username" aria-label={t("settings.users.username")} value={user.username} hidden readOnly />
        <TextField label={t("settings.account.password.new")} type="password" autoComplete="new-password" value={password}
          onChange={(e) => setPassword(e.target.value)} />
        {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
        <button type="submit" aria-label={t("settings.users.reset.confirm")} hidden />
      </form>
    </Dialog>
  );
}
