import { useId, useState } from "react";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { Button, Dialog, ListGroup, ListRow, Spinner } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";
import { markCloudflareSignIn } from "./captureCloudflareReturn";
import { CloudflareSignInFields } from "./CloudflareSignInFields";
import type { ConnectionResult } from "./connectionResult";
import { TunnelChoices } from "./TunnelChoices";
import { useCloudflareConnection } from "./useCloudflareConnection";

/** Connects from sign-in through explicit account and tunnel choices in one dialog. */
export function ConnectCloudflareDialog({ initial, tunnel, onClose, onDone, onExpired }: {
  initial: Exclude<ConnectionResult, { kind: "connected" }> | null;
  tunnel: TunnelDto;
  onClose: () => void;
  onDone: (tunnel: TunnelDto) => void;
  onExpired: () => void;
}) {
  const { choice, notice, paste, busy, connect, start, finish, clearNotice } = useCloudflareConnection(initial, onDone, onExpired);
  const createHintId = useId();
  const [key, setKey] = useState(!tunnel.oauthAvailable);
  const title = choice?.kind === "chooseAccount" ? "cloudflareConnect.chooseAccount"
    : choice?.kind === "chooseTunnel" ? "cloudflareConnect.chooseTunnel"
    : paste ? "cloudflareConnect.paste" : key ? "cloudflareConnect.keyTitle" : "cloudflareConnect.title";
  const close = () => {
    if (busy) return;
    markCloudflareSignIn(false);
    onClose();
  };

  return <Dialog open focusTitle title={t(title)}
    description={choice?.kind === "chooseTunnel" ? t("cloudflareConnect.reuseExposure") : undefined} onOpenChange={(open) => { if (!open) close(); }}
    actions={<>
      <Button onClick={close} disabled={busy}>{t("common.cancel")}</Button>
      {choice?.kind === "chooseTunnel" && <Button disabled={busy} aria-describedby={createHintId} onClick={() => void connect({ choice: { kind: "create" } })}>
        {t("cloudflareConnect.createAnother")}
      </Button>}
      {!choice && !key && <Button variant="primary" disabled={busy} onClick={() => void start()}>
        {t(tunnel.reconnectNeeded ? "cloudflareConnect.signInAgain" : "cloudflareConnect.signIn")}
      </Button>}
    </>}>
    {!choice && <>
      {tunnel.reconnectNeeded && <p>{t("cloudflareConnect.reconnectHint")}</p>}
      {tunnel.oauthAvailable && <div><Button variant="plain" disabled={busy} onClick={() => { setKey(!key); clearNotice(); }}>
        {t(key ? "cloudflareConnect.backToSignIn" : "cloudflareConnect.useKey")}
      </Button></div>}
      {key && <CloudflareSignInFields kind="key" busy={busy} submit={(apiToken) => connect({ apiToken })} />}
      {paste && <CloudflareSignInFields kind="paste" busy={busy} submit={finish} />}
      {!paste && tunnel.apiTokenConfigured && !tunnel.reconnectNeeded && !tunnel.configured && (
        <div><Button disabled={busy} onClick={() => void connect({})}>{t("cloudflareConnect.useSaved")}</Button></div>
      )}
    </>}
    {choice?.kind === "chooseAccount" && <ListGroup>
      {choice.accounts.map((account) => <ListRow key={account.id} title={<bdi>{account.name}</bdi>}
        trailing={<Button disabled={busy} onClick={() => void connect({ accountId: account.id })}
          aria-label={t("cloudflareConnect.chooseNamed", { name: account.name })}>{t("cloudflareConnect.choose")}</Button>} />)}
    </ListGroup>}
    {choice?.kind === "chooseTunnel" && <TunnelChoices tunnels={choice.tunnels} busy={busy} createHintId={createHintId}
      onUse={(tunnelId) => void connect({ choice: { kind: "use", tunnelId } })} />}
    {busy && <Spinner label={t("cloudflareConnect.working")} />}
    {notice && <p className={notice.kind === "cancelled" ? styles.note : styles.error}
      role={notice.kind === "cancelled" ? "status" : "alert"}>{notice.text}</p>}
  </Dialog>;
}
