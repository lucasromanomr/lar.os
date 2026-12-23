import { Globe, KeyRound, ShieldCheck } from "@/design/icons";
import { useCallback, useState } from "react";
import { certificatesApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { attempt } from "./attempt";
import { DomainDialog } from "./DomainDialog";
import styles from "./Remote.module.css";
import { SecretDialog } from "./SecretDialog";
import { certificateView, daysLeft } from "./status";

type Open = "none" | "domain" | "token";

/** The own domain: its settings, the Cloudflare API token and the Let's Encrypt certificate. */
export function DomainGroup({ onTokenSaved }: { onTokenSaved?: () => void } = {}) {
  const acme = useResource(useCallback(() => certificatesApi.acme(), []));
  // Issuing runs in the background on the server: poll while it is pending.
  const certificates = useResource(useCallback(() => certificatesApi.list(), []), 5_000);
  const action = useAction();
  const [open, setOpen] = useState<Open>("none");
  const close = () => setOpen("none");

  const settings = acme.data;
  const certificate = certificates.data?.find((c) => c.source === "acme");
  const view = certificateView(certificate);
  const canIssue = Boolean(settings?.domain) && (settings?.method === "http01" || settings?.cloudflareTokenSaved);
  const issue = () => void action.run("issue", async () => {
    await certificatesApi.issueAcme();
    await certificates.reload();
  });

  const footer = (
    <>
      {t("settings.remote.domain.footer")}
      {certificate?.status === "failed" && certificate.lastError && <span className={styles.error}> {certificate.lastError}</span>}
      {action.error && <span className={styles.error} role="alert"> {action.error}</span>}
    </>
  );

  return (
    <ListGroup anchor="settings.remote.domain" title={t("settings.remote.domain")} footer={footer}>
      <ListRow leading={<AppIcon icon={Globe} tone="blue" size={30} />}
        title={t("settings.remote.domain.title")}
        subtitle={settings?.domain ?? t("settings.remote.domain.none")}
        trailing={<Button size="sm" disabled={!settings} onClick={() => setOpen("domain")}>{t("settings.remote.edit")}</Button>} />
      <ListRow leading={<AppIcon icon={KeyRound} tone="orange" size={30} />}
        title={t("settings.remote.cloudflareToken")}
        subtitle={t(settings?.cloudflareTokenSaved ? "settings.remote.cloudflareToken.saved" : "settings.remote.cloudflareToken.missing")}
        trailing={<Button size="sm" disabled={!settings} onClick={() => setOpen("token")}>{t(settings?.cloudflareTokenSaved ? "settings.remote.replace" : "settings.remote.add")}</Button>} />
      <ListRow leading={<AppIcon icon={ShieldCheck} tone="green" size={30} />}
        title={t("settings.remote.domain.certificate")}
        subtitle={certificate ? t("settings.remote.cert.validFor", { names: certificate.names.join(", "), days: daysLeft(certificate.notAfter) }) : t("settings.remote.domain.certificateHint")}
        trailing={
          <span className={styles.trailing}>
            <Badge tone={view.tone} dot>{t(view.label)}</Badge>
            <Button size="sm" variant="primary" disabled={!canIssue || action.busy !== null || certificate?.status === "pending"} onClick={issue}>
              {t(certificate ? "settings.remote.domain.renew" : "settings.remote.domain.issue")}
            </Button>
          </span>
        } />

      {open === "domain" && settings && (
        <DomainDialog current={settings} onCancel={close} onSave={async (body) => {
          const error = await attempt(async () => acme.set(await certificatesApi.saveAcme(body)));
          if (!error) close();
          return error;
        }} />
      )}
      {open === "token" && (
        <SecretDialog title={t("settings.remote.cloudflareToken")} label={t("settings.remote.cloudflareToken.label")}
          hint={t("settings.remote.cloudflareToken.hint")} onCancel={close} onSave={async (token) => {
            const error = await attempt(() => certificatesApi.saveCloudflareToken(token));
            if (!error) {
              close();
              if (!settings?.cloudflareTokenSaved) onTokenSaved?.();
              await acme.reload();
            }
            return error;
          }} />
      )}
    </ListGroup>
  );
}
