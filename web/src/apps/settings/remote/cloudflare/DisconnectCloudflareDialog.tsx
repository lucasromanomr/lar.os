import { useRef, useState } from "react";
import { ApiError } from "@/api/client";
import { apiErrorText } from "@/api/errorKey";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { Button, Dialog, LinkButton, Toggle } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";
import { cloudflareCredentialErrorKey } from "./cloudflareCredentialError";
import { CLOUDFLARE_KEYS } from "./cloudflareKeyTemplate";

/** Removes the tunnel first and retries only the sign-in cleanup if that part fails. */
export function DisconnectCloudflareDialog({ tunnel, onClose, onRemoved, onChanged }: {
  tunnel: TunnelDto;
  onClose: () => void;
  onRemoved: () => void;
  onChanged: () => void;
}) {
  const [deleteRemote, setDeleteRemote] = useState(false);
  const [removed, setRemoved] = useState(!tunnel.configured);
  const [cleanupFailed, setCleanupFailed] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const oauth = tunnel.credential === "oauth";

  const disconnect = async () => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError(null);
    let tunnelRemoved = removed;
    try {
      if (!tunnelRemoved) {
        await cloudflareApi.removeTunnel(deleteRemote);
        tunnelRemoved = true;
        setRemoved(true);
        onRemoved();
      }
      if (oauth) await cloudflareApi.forgetOAuth();
      onClose();
    } catch (reason) {
      setCleanupFailed(tunnelRemoved && oauth);
      const key = reason instanceof ApiError ? cloudflareCredentialErrorKey(reason.code, tunnel.credential) : undefined;
      setError(key ? t(key) : apiErrorText(reason, {}, "cloudflareConnect.failed"));
    } finally {
      running.current = false;
      setBusy(false);
      onChanged();
    }
  };

  const title = removed ? "cloudflareConnect.forgetSignIn" : "cloudflareConnect.disconnect";
  return <Dialog open focusTitle title={t(title)} onOpenChange={(open) => { if (!open && !busy) onClose(); }}
    actions={<>
      <Button disabled={busy} onClick={onClose}>{t(cleanupFailed ? "common.close" : "common.cancel")}</Button>
      <Button variant="danger" disabled={busy} onClick={() => void disconnect()}>
        {t(cleanupFailed ? "common.retry" : title)}
      </Button>
    </>}>
    {!removed && <p>{t("cloudflareConnect.disconnectHint")}</p>}
    {removed && !cleanupFailed && <p>{t("cloudflareConnect.forgetHint")}</p>}
    {!removed && tunnel.createdByLaros && <div className={styles.switchRow}>
      <span>{t("cloudflareConnect.deleteRemote")}</span>
      <Toggle label={t("cloudflareConnect.deleteRemote")} checked={deleteRemote} disabled={busy} onChange={setDeleteRemote} />
    </div>}
    {tunnel.credential === "apiKey" && <>
      <p>{t("cloudflareConnect.keepKey")}</p>
      <div><LinkButton href={CLOUDFLARE_KEYS} target="_blank" rel="noopener noreferrer">{t("cloudflareConnect.manageKeys")}</LinkButton></div>
    </>}
    {cleanupFailed && tunnel.configured && <p role="status">{t("cloudflareConnect.partialDisconnect")}</p>}
    {error && <p className={styles.error} role="alert">{error}</p>}
  </Dialog>;
}
