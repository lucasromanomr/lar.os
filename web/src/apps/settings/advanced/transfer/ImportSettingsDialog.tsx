import { type FormEvent, useRef, useState } from "react";
import { apiErrorText } from "@/api/errorKey";
import { settingsTransferApi } from "@/api/settingsTransfer";
import { Button, Dialog, Spinner, TextField } from "@/design";
import { t } from "@/i18n";
import { waitForRestart } from "../waitForRestart";
import { fileToBase64 } from "./transferFile";
import styles from "./Transfer.module.css";

const CHECK_EVERY_MS = 1500;
const GIVE_UP_AFTER_MS = 180_000;
const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

type Props = {
  onClose: () => void;
  /** What happens once the server is back: by default, a reload to the sign-in screen. */
  onBack?: () => void;
};

/**
 * Picks a settings file, asks for its password and replaces the settings. Once accepted the server
 * restarts and everyone signs in again, so the dialog only waits and then reloads.
 */
export function ImportSettingsDialog({ onClose, onBack = () => window.location.reload() }: Props) {
  const input = useRef<HTMLInputElement>(null);
  const [file, setFile] = useState<File | null>(null);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [step, setStep] = useState<"form" | "busy" | "restarting" | "late">("form");

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!file) return;
    setStep("busy");
    setError(null);
    try {
      await settingsTransferApi.import(await fileToBase64(file), password);
      setStep("restarting");
      const back = await waitForRestart({ reachable: settingsTransferApi.reachable, sleep, intervalMs: CHECK_EVERY_MS, limitMs: GIVE_UP_AFTER_MS });
      if (back) onBack();
      else setStep("late");
    } catch (cause) {
      setError(apiErrorText(cause, {}, "settings.advanced.transfer.failed"));
      setStep("form");
    }
  };

  if (step === "restarting" || step === "late") {
    return (
      <Dialog open onOpenChange={() => {}} title={t("settings.advanced.transfer.restarting")}
        actions={step === "late" ? <Button variant="primary" onClick={onBack}>{t("settings.advanced.factoryReset.reload")}</Button> : null}>
        {step === "late" ? <p>{t("settings.advanced.factoryReset.late")}</p> : <Spinner label={t("settings.advanced.transfer.restarting")} />}
      </Dialog>
    );
  }
  const busy = step === "busy";
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()} title={t("settings.advanced.transfer.importTitle")}
      description={t("settings.advanced.transfer.importBody")}
      actions={<>
        <Button variant="plain" disabled={busy} onClick={onClose}>{t("settings.cancel")}</Button>
        <Button variant="danger" type="submit" form="settings-import-form" disabled={busy || !file || password === ""}>
          {t("settings.advanced.transfer.replace")}
        </Button>
      </>}>
      <form id="settings-import-form" className={styles.form} onSubmit={(event) => void submit(event)}>
        <div className={styles.file}>
          <Button size="sm" onClick={() => input.current?.click()}>{t("settings.advanced.transfer.choose")}</Button>
          <span className={styles.fileName}>{file?.name ?? t("settings.advanced.transfer.noFile")}</span>
          <input ref={input} type="file" accept=".larsettings" hidden aria-label={t("settings.advanced.transfer.choose")}
            onChange={(event) => setFile(event.target.files?.[0] ?? null)} />
        </div>
        <TextField label={t("settings.advanced.transfer.filePassword")} type="password" autoComplete="off"
          value={password} onChange={(event) => setPassword(event.target.value)} error={error ?? undefined} />
      </form>
    </Dialog>
  );
}
