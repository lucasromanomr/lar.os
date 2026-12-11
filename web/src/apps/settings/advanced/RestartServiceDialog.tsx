import { useState } from "react";
import { apiErrorText } from "@/api/errorKey";
import { diagnosticsApi } from "@/api/diagnostics";
import { factoryResetApi } from "@/api/factoryReset";
import { Button, Dialog, Spinner } from "@/design";
import { t } from "@/i18n";
import { waitForRestart } from "./waitForRestart";

const CHECK_EVERY_MS = 1000;
const GIVE_UP_AFTER_MS = 60_000;
const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

type Step = { kind: "confirm"; busy: boolean; error: string | null } | { kind: "restarting" } | { kind: "late" };

export type RestartServiceDialogProps = {
  onClose: () => void;
  /** What happens once LarOS is back: by default, a reload so the page talks to the new process. */
  onBack?: () => void;
};

/** Confirms, restarts the LarOS service and waits for it to answer again. */
export function RestartServiceDialog({ onClose, onBack = () => window.location.reload() }: RestartServiceDialogProps) {
  const [step, setStep] = useState<Step>({ kind: "confirm", busy: false, error: null });

  const restart = async () => {
    setStep({ kind: "confirm", busy: true, error: null });
    try {
      await diagnosticsApi.restart();
    } catch (error) {
      setStep({ kind: "confirm", busy: false, error: apiErrorText(error, {}, "settings.advanced.diagnostics.restartFailed") });
      return;
    }
    setStep({ kind: "restarting" });
    const back = await waitForRestart({ reachable: factoryResetApi.reachable, sleep, intervalMs: CHECK_EVERY_MS, limitMs: GIVE_UP_AFTER_MS });
    if (back) onBack();
    else setStep({ kind: "late" });
  };

  if (step.kind !== "confirm") {
    const late = step.kind === "late";
    return (
      <Dialog open onOpenChange={() => {}} title={t("settings.advanced.diagnostics.restarting")}
        actions={late ? <Button variant="primary" onClick={onBack}>{t("settings.advanced.factoryReset.reload")}</Button> : null}>
        {late ? <p>{t("settings.advanced.factoryReset.late")}</p> : <Spinner label={t("settings.advanced.diagnostics.restarting")} />}
      </Dialog>
    );
  }
  return (
    <Dialog open onOpenChange={(open) => !open && !step.busy && onClose()}
      title={t("settings.advanced.diagnostics.confirm")}
      description={step.error ?? t("settings.advanced.diagnostics.confirmBody")}
      actions={<>
        <Button variant="plain" disabled={step.busy} onClick={onClose}>{t("settings.cancel")}</Button>
        <Button variant="primary" disabled={step.busy} onClick={() => void restart()}>{t("settings.advanced.diagnostics.restartButton")}</Button>
      </>} />
  );
}
