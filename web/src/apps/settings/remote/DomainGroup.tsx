import { Globe, ShieldCheck } from "@/design/icons";
import { useCallback, useState } from "react";
import { certificatesApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { attempt } from "./attempt";
import { DomainDialog } from "./DomainDialog";
import styles from "./Remote.module.css";
import { certificateView, daysLeft } from "./status";

type Open = "none" | "domain";

/** The own domain and its Let's Encrypt certificate share the Cloudflare connection. */
export function DomainGroup({ cloudflareReady }: { cloudflareReady?: boolean } = {}) {
  const acme = useResource(useCallback(() => certificatesApi.acme(), []));
  // Issuing runs in the background on the server: poll while it is pending.
  const certificates = useResource(useCallback(() => certificatesApi.list(), []), 5_000);
  const action = useAction();
  const [open, setOpen] = useState<Open>("none");
  const close = () => setOpen("none");

  const settings = acme.data;
  const certificate = certificates.data?.find((c) => c.source === "acme");
  const view = certificateView(certificate);
  const canIssue = Boolean(settings?.domain) && (settings?.method === "http01" || (cloudflareReady ?? settings?.cloudflareTokenSaved));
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
    </ListGroup>
  );
}
