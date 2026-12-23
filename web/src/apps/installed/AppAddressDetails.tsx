import { appsApi } from "@/api/apps";
import { useAsync } from "@/lib/useAsync";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import type { AppDto } from "@/api/generated/AppDto";
import { isAdmin } from "@/auth/currentUser";
import { ListGroup, ListRow, Button, Spinner } from "@/design";
import { t } from "@/i18n";
import { notifyAppsChanged } from "@/lib/appJobs/appEvents";
import { AppAddressRow } from "../settings/remote/appAddresses/AppAddressRow";
import { addressSuffix, memberAddress } from "../settings/remote/appAddresses/addressPresentation";
import styles from "../settings/remote/appAddresses/AppAddressRow.module.css";
import { useAppAddresses } from "../settings/remote/appAddresses/addressResource";

/** Gives app details the same address row without reading administrative data for a member. */
export function AppAddressDetails({ app }: { app: AppDto }) {
  const admin = isAdmin();
  const addresses = useAppAddresses(admin);
  const { version } = useAppsOverview();
  const needsAddress = !admin && !app.publicHost && app.publicAccess === undefined;
  const display = useAsync(needsAddress ? `${app.id}:${version}` : "", () =>
    needsAddress ? appsApi.address(app.id) : Promise.resolve(null),
  );
  const data = addresses.data?.value;
  const row = admin ? data?.apps.find((entry) => entry.appId === app.id) : memberAddress({ ...app, displayAddress: needsAddress ? display.data ?? undefined : undefined });
  if (!admin && !row) return null;
  return <ListGroup title={t("appAddresses.rows.section")}>
    {row && <AppAddressRow row={row} webPath={app.webPath} suffix={data ? addressSuffix(data) : null} manage={admin} onChanged={() => {
      notifyAppsChanged();
      void addresses.reload();
    }} />}
    {admin && !addresses.data && !addresses.failed && <ListRow title={<Spinner label={t("appAddresses.loading")} />} />}
    {admin && !row && (addresses.data?.error || addresses.failed) &&
      <ListRow multiline title={<span role="alert">{addresses.data?.error ?? t("common.loadFailed")}</span>}
        trailing={<Button size="sm" onClick={() => void addresses.reload()}>{t("common.retry")}</Button>} />}
    {admin && data && !data.handMadeKnown && <ListRow multiline title={<span className={styles.notice}>{t("appAddresses.rows.handMadeUnknown")}</span>} />}
    {admin && data && !row && <ListRow multiline title={t("appAddresses.rows.unavailable")} />}
  </ListGroup>;
}
