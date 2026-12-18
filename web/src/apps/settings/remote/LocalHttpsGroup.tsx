import { House } from "@/design/icons";
import { useCallback } from "react";
import { LOCAL_CA_PROFILE_URL, LOCAL_CA_URL, certificatesApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import styles from "./Remote.module.css";
import { certificateView, daysLeft } from "./status";

/** HTTPS on the home network with LarOS's own authority, and the files devices install to trust it. */
export function LocalHttpsGroup() {
  const certificates = useResource(useCallback(() => certificatesApi.list(), []));
  const action = useAction();
  const local = certificates.data?.find((c) => c.source === "local");
  const view = certificateView(local);

  const toggle = () =>
    void action.run("local", async () => {
      await (local ? certificatesApi.disableLocal() : certificatesApi.enableLocal());
      await certificates.reload();
    });

  const footer = (
    <>
      {t("settings.remote.local.footer")}
      {local && (
        <span className={styles.links}>
          <a className={styles.link} href={LOCAL_CA_PROFILE_URL} download>{t("settings.remote.local.profile")}</a>
          <a className={styles.link} href={LOCAL_CA_URL} download>{t("settings.remote.local.crt")}</a>
        </span>
      )}
      {action.error && <span className={styles.error} role="alert"> {action.error}</span>}
    </>
  );

  return (
    <ListGroup anchor="settings.remote.local" title={t("settings.remote.local")} footer={footer}>
      <ListRow
        leading={<AppIcon icon={House} tone="green" size={30} />}
        title={t("settings.remote.local.title")}
        subtitle={local ? t("settings.remote.cert.validFor", { names: local.names.join(", "), days: daysLeft(local.notAfter) }) : t("settings.remote.local.subtitle")}
        trailing={
          <span className={styles.trailing}>
            <Badge tone={view.tone} dot>{t(view.label)}</Badge>
            <Button size="sm" variant={local ? "secondary" : "primary"} disabled={action.busy !== null || certificates.data === null} onClick={toggle}>
              {local ? t("settings.remote.turnOff") : t("settings.remote.turnOn")}
            </Button>
          </span>
        }
      />
    </ListGroup>
  );
}
