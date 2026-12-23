import { useAppAddresses } from "@/apps/settings/remote/appAddresses/addressResource";
import { AddressHostname } from "@/apps/settings/remote/appAddresses/AddressHostname";
import { LinkButton } from "@/design";
import { addressOpenUrl } from "@/apps/settings/remote/appAddresses/addressPresentation";
import { useAppsOverview } from "./useAppsOverview";
import { t } from "@/i18n";
import styles from "./InstalledAddress.module.css";

/** Shows the current public address in an already completed installation result. */
export function InstalledAddress({ appId }: { appId: string }) {
  const data = useAppAddresses().data?.value;
  const host = data?.enabled ? data.apps.find((app) => app.appId === appId)?.hostname : null;
  const page = useAppsOverview().data?.apps.find((app) => app.id === appId)?.webPath;
  if (!host) return null;
  return <div className={styles.result}>
    <AddressHostname hostname={host} />
    <LinkButton variant="plain" size="sm" href={addressOpenUrl(`https://${host}`, page)} target="_blank" rel="noopener noreferrer">
      {t("appAddresses.rows.open")}
    </LinkButton>
  </div>;
}
