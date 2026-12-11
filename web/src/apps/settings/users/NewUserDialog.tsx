import { type FormEvent, useState } from "react";
import type { RoleDto } from "@/api/generated/RoleDto";
import type { UserDto } from "@/api/generated/UserDto";
import { usersApi } from "@/api/users";
import { Button, Dialog, Segmented, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import styles from "../account/Account.module.css";
import { roleKey } from "./userText";

const ROLES: readonly RoleDto[] = ["member", "admin"];

/** Adds an account: user name, first password and role. */
export function NewUserDialog({ onClose, onAdded }: { onClose: () => void; onAdded: (user: UserDto) => void }) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<RoleDto>("member");
  const action = useAction();
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    void action.run("add", async () => onAdded(await usersApi.create({ username, password, role })));
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.users.add")} description={t("settings.users.add.hint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={action.busy !== null || !username || !password} onClick={() => submit()}>{t("settings.users.add.confirm")}</Button>
      </>}>
      <form className={styles.form} onSubmit={submit}>
        <TextField label={t("settings.users.username")} value={username} autoCapitalize="none" autoCorrect="off" spellCheck={false}
          autoComplete="off" maxLength={32} onChange={(e) => setUsername(e.target.value)} />
        <TextField label={t("settings.users.firstPassword")} type="password" autoComplete="new-password" value={password}
          onChange={(e) => setPassword(e.target.value)} />
        <Segmented label={t("settings.users.role")} value={role} onChange={setRole}
          options={ROLES.map((r) => ({ value: r, label: t(roleKey(r)) }))} />
        <p className={styles.hint}>{t(role === "admin" ? "settings.users.role.admin.hint" : "settings.users.role.member.hint")}</p>
        {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
        <button type="submit" aria-label={t("settings.users.add.confirm")} hidden />
      </form>
    </Dialog>
  );
}
