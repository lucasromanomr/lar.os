import { type FormEvent, useState } from "react";
import { factoryResetApi } from "@/api/factoryReset";
import { apiErrorText } from "@/api/errorKey";
import { Button, Dialog, ListGroup, ListRow, Spinner, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import { waitForRestart } from "./waitForRestart";

/** Seconds between checks while the server restarts, and how long to wait in all. */
const CHECK_EVERY_MS = 1500;
const GIVE_UP_AFTER_MS = 180_000;

type Step =
  | { kind: "confirm"; busy: boolean; error: string | null }
  | { kind: "restarting"; backup: string | null }
  | { kind: "late"; backup: string | null };

export type FactoryResetDialogProps = {
  onClose: () => void;
  /** What happens once the server is back: by default, a reload into the first-run setup. */
  onBack?: () => void;
};

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * Asks for the password, starts the reset and waits for the server to restart. It cannot be
 * closed once the reset started: the account it was opened with no longer exists afterwards.
 */
export function FactoryResetDialog({ onClose, onBack = () => window.location.reload() }: FactoryResetDialogProps) {
  const [password, setPassword] = useState("");
  const [eraseBackup, setEraseBackup] = useState(false);
  const [step, setStep] = useState<Step>({ kind: "confirm", busy: false, error: null });

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setStep({ kind: "confirm", busy: true, error: null });
    try {
      const { backup } = await factoryResetApi.start(password, eraseBackup);
      setStep({ kind: "restarting", backup });
      const back = await waitForRestart({ reachable: factoryResetApi.reachable, sleep, intervalMs: CHECK_EVERY_MS, limitMs: GIVE_UP_AFTER_MS });
      if (back) onBack();
      else setStep({ kind: "late", backup });
    } catch (error) {
      setStep({ kind: "confirm", busy: false, error: apiErrorText(error, {}, "settings.advanced.factoryReset.failed") });
    }
  };

  if (step.kind !== "confirm") {
    const late = step.kind === "late";
    return (
      <Dialog open onOpenChange={() => {}} title={t("settings.advanced.factoryReset.restarting")}
        description={step.backup === null ? t("settings.advanced.factoryReset.nothingKept") : t("settings.advanced.factoryReset.backupKept", { backup: step.backup })}
        actions={late ? <Button variant="primary" onClick={onBack}>{t("settings.advanced.factoryReset.reload")}</Button> : null}>
        {late ? <p>{t("settings.advanced.factoryReset.late")}</p> : <Spinner label={t("settings.advanced.factoryReset.restarting")} />}
      </Dialog>
    );
  }
  return (
    <Dialog open onOpenChange={(open) => !open && !step.busy && onClose()}
      title={t("settings.advanced.factoryReset.confirm")}
      description={t("settings.advanced.factoryReset.confirmBody")}
      actions={<>
        <Button variant="plain" disabled={step.busy} onClick={onClose}>{t("settings.cancel")}</Button>
        <Button variant="danger" type="submit" form="factory-reset-form" disabled={step.busy || password === ""}>
          {t("settings.advanced.factoryReset.erase")}
        </Button>
      </>}>
      <form id="factory-reset-form" onSubmit={(event) => void submit(event)}>
        <TextField label={t("settings.advanced.factoryReset.password")} type="password" autoComplete="current-password"
          value={password} onChange={(event) => setPassword(event.target.value)} error={step.error ?? undefined} autoFocus />
        <ListGroup footer={t("settings.advanced.factoryReset.eraseBackupHint")}>
          <ListRow title={t("settings.advanced.factoryReset.eraseBackup")}
            trailing={<Toggle label={t("settings.advanced.factoryReset.eraseBackup")} checked={eraseBackup} disabled={step.busy} onChange={setEraseBackup} />} />
        </ListGroup>
      </form>
    </Dialog>
  );
}
