import { type FormEvent, useState } from "react";
import type { SetupKeyDto } from "@/api/generated/SetupKeyDto";
import { twoFactorApi } from "@/api/twoFactor";
import { Button, Dialog, QrCode, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../../useAction";
import { RecoveryCodes } from "./RecoveryCodes";
import { groupSecret } from "./recoveryText";
import styles from "./TwoFactor.module.css";

type Step = { kind: "password" } | { kind: "scan"; key: SetupKeyDto } | { kind: "codes"; codes: string[] };

/**
 * Turning two-factor on in three steps: the password, then the QR code (or the key typed by
 * hand) and the first code from the app, then the recovery codes, shown this once.
 */
export function SetupDialog({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [step, setStep] = useState<Step>({ kind: "password" });
  const [value, setValue] = useState("");
  const action = useAction();
  const next = (event?: FormEvent) => {
    event?.preventDefault();
    if (step.kind === "codes") return onDone();
    if (!value.trim()) return;
    void action.run("step", async () => {
      if (step.kind === "password") setStep({ kind: "scan", key: await twoFactorApi.setup(value) });
      else setStep({ kind: "codes", codes: (await twoFactorApi.confirm(value.trim())).recoveryCodes });
      setValue("");
    });
  };
  const description = t(`settings.account.twoFactor.setup.${step.kind}`);
  const confirmKey = step.kind === "password" ? "settings.account.twoFactor.continue" : step.kind === "scan" ? "settings.account.twoFactor.turnOn" : "settings.account.twoFactor.done";
  return (
    <Dialog open onOpenChange={(open) => !open && (step.kind === "codes" ? onDone() : onClose())}
      title={t(step.kind === "codes" ? "settings.account.twoFactor.codes.title" : "settings.account.twoFactor.setup.title")}
      description={description}
      actions={<>
        {step.kind !== "codes" && <Button onClick={onClose}>{t("common.cancel")}</Button>}
        <Button variant="primary" disabled={action.busy !== null} onClick={() => next()}>{t(confirmKey)}</Button>
      </>}>
      <form className={styles.body} onSubmit={next}>
        {step.kind === "scan" && (
          <div className={styles.scan}>
            <QrCode value={step.key.uri} label={t("settings.account.twoFactor.setup.qr")} />
            <p className={styles.secret}>{groupSecret(step.key.secret)}</p>
          </div>
        )}
        {step.kind === "codes" ? <RecoveryCodes codes={step.codes} /> : step.kind === "password" ? (
          <TextField label={t("settings.account.password.current")} type="password" autoComplete="current-password" autoFocus
            value={value} onChange={(e) => setValue(e.target.value)} />
        ) : (
          <TextField label={t("settings.account.twoFactor.setup.code")} autoComplete="one-time-code" inputMode="numeric"
            value={value} onChange={(e) => setValue(e.target.value)} />
        )}
        {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
        <button type="submit" aria-label={t(confirmKey)} hidden />
      </form>
    </Dialog>
  );
}
