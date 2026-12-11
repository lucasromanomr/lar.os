import { useCallback, useState } from "react";
import type { TailscaleSettingsDto } from "@/api/generated/TailscaleSettingsDto";
import { tailscaleApi } from "@/api/remoteAccess";
import { Button, Dialog } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { useResource } from "../useResource";
import styles from "./Remote.module.css";
import { turnOffWarnings, viaTailscale } from "./status";

type Props = {
  settings: TailscaleSettingsDto | null;
  onCancel: () => void;
  /** Turns Tailscale off; answers the message key of a failure, or `null`. */
  onConfirm: () => Promise<MessageKey | null>;
};

/**
 * Asks before turning Tailscale off. Says what is kept (sign-in, options and the key, so turning it back
 * on is one tap) and what stops: published apps and this very page when it came through Tailscale.
 * While SSH only takes sign-ins over the tailnet the server refuses, so the button is off and the
 * dialog says where to change that.
 */
export function TurnOffTailscaleDialog({ settings, onCancel, onConfirm }: Props) {
  const exposures = useResource(useCallback(() => tailscaleApi.exposures(), []));
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);
  const blocked = settings?.sshNeedsTailnet === true;
  const activeExposures = (exposures.data ?? []).filter((e) => e.active).length;
  const warnings = turnOffWarnings({ activeExposures, viaTailscale: viaTailscale(window.location.hostname) });

  const confirm = async () => {
    setSaving(true);
    setError(await onConfirm());
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.tailscale.offTitle")}
      description={t(settings?.hasKey ? "settings.remote.tailscale.offKeepsKey" : "settings.remote.tailscale.offKeeps")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="danger" onClick={() => void confirm()} disabled={blocked || saving}>
            {t("settings.remote.tailscale.turnOff")}
          </Button>
        </>
      }>
      {blocked && <p className={styles.error} role="alert">{t("errors.tailscaleNeededBySsh")}</p>}
      {warnings.map((key) => (
        <p key={key} className={styles.note}>{t(key, { count: activeExposures })}</p>
      ))}
      {error && <p className={styles.error} role="alert">{t(error)}</p>}
    </Dialog>
  );
}
