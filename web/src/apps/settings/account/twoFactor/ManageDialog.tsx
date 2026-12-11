import { type FormEvent, useState } from "react";
import type { TwoFactorStatusDto } from "@/api/generated/TwoFactorStatusDto";
import { twoFactorApi } from "@/api/twoFactor";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../../useAction";
import { RecoveryCodes } from "./RecoveryCodes";
import styles from "./TwoFactor.module.css";

type Props = { status: TwoFactorStatusDto; onClose: () => void; onChanged: () => void };

/** With two-factor on: new recovery codes or turning it off, both after the password. */
export function ManageDialog({ status, onClose, onChanged }: Props) {
  const [password, setPassword] = useState("");
  const [codes, setCodes] = useState<string[] | null>(null);
  const action = useAction();
  const renew = (event?: FormEvent) => {
    event?.preventDefault();
    if (!password) return;
    void action.run("renew", async () => {
      setCodes((await twoFactorApi.renewCodes(password)).recoveryCodes);
      onChanged();
    });
  };
  const turnOff = () => {
    if (!password) return;
    void action.run("off", async () => {
      await twoFactorApi.turnOff(password);
      onChanged();
      onClose();
    });
  };
  if (codes) {
    return (
      <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.account.twoFactor.codes.title")}
        description={t("settings.account.twoFactor.setup.codes")}
        actions={<Button variant="primary" onClick={onClose}>{t("settings.account.twoFactor.done")}</Button>}>
        <RecoveryCodes codes={codes} />
      </Dialog>
    );
  }
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.account.twoFactor")}
      description={t("settings.account.twoFactor.manage.hint", { count: String(status.recoveryCodesLeft) })}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button disabled={action.busy !== null} onClick={() => renew()}>{t("settings.account.twoFactor.manage.renew")}</Button>
        <Button variant="danger" disabled={action.busy !== null} onClick={turnOff}>{t("settings.account.twoFactor.turnOff")}</Button>
      </>}>
      <form className={styles.body} onSubmit={renew}>
        <TextField label={t("settings.account.password.current")} type="password" autoComplete="current-password" autoFocus
          value={password} onChange={(e) => setPassword(e.target.value)} />
        {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
        <button type="submit" aria-label={t("settings.account.twoFactor.manage.renew")} hidden />
      </form>
    </Dialog>
  );
}
