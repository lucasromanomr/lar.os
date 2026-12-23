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
  const { choice, notice, paste, busy, connect, start, finish, clearNotice } = useCloudflareConnection(initial, tunnel.credential, onDone, onExpired);
  const createHintId = useId();
  const formId = useId();
  const [key, setKey] = useState(!tunnel.oauthAvailable && !paste);
  const [value, setValue] = useState("");
  const form = key || (!tunnel.oauthAvailable && !paste) ? "key" : paste ? "paste" : null;
  const title = choice?.kind === "chooseAccount" ? "cloudflareConnect.chooseAccount"
    : choice?.kind === "chooseTunnel" ? "cloudflareConnect.chooseTunnel"
    : form === "paste" ? "cloudflareConnect.paste" : key ? "cloudflareConnect.keyTitle" : "cloudflareConnect.title";
  const close = () => {
    if (busy) return;
    markCloudflareSignIn(false);
    onClose();
  };

  const signIn = () => void start();
  const signInLabel = t(tunnel.reconnectNeeded ? "cloudflareConnect.signInAgain" : "cloudflareConnect.signIn");
  const submit = () => {
    if (busy || !value.trim()) return;
    if (form === "paste") {
      void finish(value.trim());
      setValue("");
    } else if (form === "key") {
      void connect({ apiToken: value.trim() }).then((done) => { if (done) setValue(""); });
    }
  };

  return <Dialog open focusTitle title={t(title)}
    description={choice?.kind === "chooseTunnel" ? t("cloudflareConnect.reuseExposure") : undefined} onOpenChange={(open) => { if (!open) close(); }}
    actions={<>
      <Button onClick={close} disabled={busy}>{t("common.cancel")}</Button>
      {choice?.kind === "chooseTunnel" && <Button disabled={busy} aria-describedby={createHintId} onClick={() => void connect({ choice: { kind: "create" } })}>
        {t("cloudflareConnect.createAnother")}
      </Button>}
      {!choice && form && <Button variant="primary" type="submit" form={formId} disabled={busy || !value.trim()}>
        {t(form === "key" ? "cloudflareConnect.continue" : "cloudflareConnect.submitResponse")}
      </Button>}
      {!choice && !form && tunnel.oauthAvailable && <Button variant="primary" disabled={busy} onClick={signIn}>
        {signInLabel}
      </Button>}
    </>}>
    {!choice && <>
      {tunnel.reconnectNeeded && <p>{t("cloudflareConnect.reconnectHint")}</p>}
      {!form && tunnel.oauthAvailable && <p>{t("cloudflareConnect.signInHint")}</p>}
      {form && <CloudflareSignInFields id={formId} kind={form} busy={busy} value={value} onChange={setValue} submit={submit} />}
      {tunnel.oauthAvailable && <div className={styles.stepActions}>
        {form === "paste" && <Button variant="plain" disabled={busy} onClick={signIn}>{signInLabel}</Button>}
        <Button variant="plain" disabled={busy} onClick={() => { setValue(""); setKey(!key); clearNotice(); }}>
          {t(key ? "cloudflareConnect.backToSignIn" : "cloudflareConnect.useKey")}
        </Button>
      </div>}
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
