import { type FormEvent, useState } from "react";
import type { TailscaleSettingsDto } from "@/api/generated/TailscaleSettingsDto";
import type { UpRequest } from "@/api/generated/UpRequest";
import { Button, Dialog, TextField, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import { AuthKeySteps } from "./AuthKeySteps";
import styles from "./Remote.module.css";
import { authKeyError } from "./status";

type Props = {
  /** What LarOS kept from the last sign-in; the form starts from it. */
  initial?: TailscaleSettingsDto | null;
  onCancel: () => void;
  onConnect: (body: UpRequest) => Promise<MessageKey | null>;
};

/**
 * Joins the tailnet: with an auth key, or empty to get a sign-in link (or to use the key LarOS kept).
 * A typed key is kept on the server unless the owner turns that off, so Tailscale can be turned off and
 * back on, even after signing out, without pasting it again.
 */
export function ConnectTailscaleDialog({ initial, onCancel, onConnect }: Props) {
  const [authKey, setAuthKey] = useState("");
  const [rememberKey, setRememberKey] = useState(true);
  const [hostname, setHostname] = useState(initial?.hostname ?? "");
  const [ssh, setSsh] = useState(initial?.ssh ?? false);
  const [advertiseLan, setAdvertiseLan] = useState(initial?.advertiseLan ?? false);
  const [keyError, setKeyError] = useState<MessageKey | null>(null);
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const problem = authKeyError(authKey);
    setKeyError(problem);
    if (problem) return;
    setSaving(true);
    const body: UpRequest = { ssh, exitNode: initial?.exitNode ?? false, advertiseLan, rememberKey };
    if (authKey.trim()) body.authKey = authKey.trim();
    if (hostname.trim()) body.hostname = hostname.trim();
    setError(await onConnect(body));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.tailscale.connectTitle")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-tailscale-form" disabled={saving}>{t("settings.remote.tailscale.connect")}</Button>
        </>
      }>
      <form id="lar-tailscale-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <AuthKeySteps onPaste={setAuthKey} />
        <TextField label={t("settings.remote.tailscale.authKey")} value={authKey} type="password" autoComplete="off"
          spellCheck={false} placeholder="tskey-auth-…" onChange={(e) => setAuthKey(e.currentTarget.value)}
          error={keyError ? t(keyError) : undefined} />
        <p className={styles.note}>{t(initial?.hasKey ? "settings.remote.tailscale.keptKeyHint" : "settings.remote.tailscale.authKeyHint")}</p>
        <label className={styles.switchRow}>
          {t("settings.remote.tailscale.rememberKey")}
          <Toggle label={t("settings.remote.tailscale.rememberKey")} checked={rememberKey} onChange={setRememberKey} />
        </label>
        <p className={styles.note}>{t("settings.remote.tailscale.rememberHint")}</p>
        <TextField label={t("settings.remote.tailscale.deviceName")} value={hostname} autoComplete="off"
          autoCapitalize="none" placeholder="laros" onChange={(e) => setHostname(e.currentTarget.value)} />
        <label className={styles.switchRow}>
          {t("settings.remote.tailscale.ssh")}
          <Toggle label={t("settings.remote.tailscale.ssh")} checked={ssh} onChange={setSsh} />
        </label>
        <label className={styles.switchRow}>
          {t("settings.remote.tailscale.lan")}
          <Toggle label={t("settings.remote.tailscale.lan")} checked={advertiseLan} onChange={setAdvertiseLan} />
        </label>
        <p className={styles.note}>{t("settings.remote.tailscale.lanHint")}</p>
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
