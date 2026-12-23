import { useRef, useState, type MouseEvent } from "react";
import { apiErrorKey } from "@/api/errorKey";
import { appAddressesApi } from "@/api/remoteAccess";
import { requestOpenApp } from "@/apps/openRequests";
import { AppIcon, Button, Dialog, IconButton, LinkButton, ListRow, Menu, type MenuItem } from "@/design";
import { Ellipsis, Package } from "@/design/icons";
import { t } from "@/i18n";
import { copyText } from "@/lib/clipboard/copyText";
import { openSettingsPage } from "../../navigation";
import { useAction } from "../../useAction";
import { AddressEditDialog } from "./AddressEditDialog";
import { HandMadeAddress } from "./HandMadeAddress";
import { addressOpenUrl, canName, type AddressRow } from "./addressPresentation";
import styles from "./AppAddressRow.module.css";

type Props = {
  row: AddressRow;
  suffix?: string | null;
  manage: boolean;
  onChanged?: () => void;
  /** The app page on this host, when known from the installed apps list. */
  webPath?: string;
};

const PUBLIC_NAMES = "settings.remote.publications";

function publicNames(event: MouseEvent<HTMLAnchorElement>) {
  if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
  event.preventDefault();
  openSettingsPage("remote", PUBLIC_NAMES);
  requestOpenApp("settings");
}

/** The same address controls in Remote access and in the installed app's details. */
export function AppAddressRow({ row, suffix, manage, onChanged, webPath }: Props) {
  const trigger = useRef<HTMLButtonElement>(null);
  const [dialog, setDialog] = useState<"edit" | "off" | null>(null);
  const [copy, setCopy] = useState<"ok" | "error" | null>(null);
  const action = useAction((error) => apiErrorKey(error, {}, "appAddresses.rows.saveFailed"));
  const url = row.hostname ? `https://${row.hostname}` : null;
  const openUrl = url ? addressOpenUrl(url, webPath) : null;
  const editable = manage && canName(row);
  const busy = action.busy !== null;
  const items: MenuItem[] = [];
  const openDialog = (next: typeof dialog) => {
    action.clearError();
    setDialog(next);
  };

  const setEnabled = async (enabled: boolean) => {
    const saved = await action.run("enabled", () => appAddressesApi.setEnabled(row.appId, { enabled }));
    if (saved) { setDialog(null); onChanged?.(); }
  };
  if (url && openUrl && row.state !== "published") {
    items.push({ label: t("appAddresses.rows.open"), onSelect: () => window.open(openUrl, "_blank", "noopener,noreferrer") });
    items.push({ label: t("appAddresses.rows.copy"), onSelect: () => {
      void copyText(url).then((ok) => setCopy(ok ? "ok" : "error"));
    } });
  }
  if (editable && suffix) items.push({ label: t("appAddresses.rows.edit"), onSelect: () => openDialog("edit") });
  if (manage && row.state === "active") {
    items.push({ label: t("appAddresses.rows.turnOff"), danger: true, onSelect: () => openDialog("off") });
  }
  if (manage && row.state === "off" && row.reason === "disabled") {
    items.push({ label: t("appAddresses.rows.turnOn"), disabled: busy, onSelect: () => void setEnabled(true) });
  }

  const state = row.reason === "conflict" || row.reason === "featureOff" ? row.reason : row.state;
  return <>
    <ListRow leading={<AppIcon icon={Package} tone="graphite" size={32} src={row.icon} />}
      title={<bdi className={styles.name}>{row.name}</bdi>}
      subtitle={<span className={styles.details}>
        {openUrl && <a className={styles.address} href={openUrl} target="_blank" rel="noopener noreferrer">{row.hostname}</a>}
        <span>{t(`appAddresses.rows.state.${state}`)}</span>
        {row.ignoredLabel && manage && <span className={styles.notice}>
          {t(row.state === "active" ? "appAddresses.rows.ignored" : "appAddresses.rows.ignoredUnavailable", { name: row.ignoredLabel })}
        </span>}
        {editable && !suffix && <span className={styles.notice}>{t("appAddresses.rows.domainUnavailable")}</span>}
        {copy && <span role="status">{t(copy === "ok" ? "appAddresses.rows.copied" : "appAddresses.rows.copyFailed")}</span>}
        {action.error && !dialog && <span role="alert">{action.error}</span>}
        {row.handMadeHostnames.map((host) => <HandMadeAddress key={host} hostname={host} webPath={webPath} />)}
      </span>}
      trailing={row.state === "published" && manage
        ? <LinkButton size="sm" variant="plain" href={`/?open=settings#${PUBLIC_NAMES}`} onClick={publicNames}>{t(PUBLIC_NAMES)}</LinkButton>
        : items.length ? <Menu align="end" items={items} trigger={<IconButton ref={trigger} variant="ghost"
          label={t("appAddresses.rows.actions", { app: row.name })}><Ellipsis aria-hidden="true" /></IconButton>} /> : undefined}
    />
    {dialog === "edit" && suffix && <AddressEditDialog row={row} suffix={suffix} returnFocus={trigger}
      onClose={() => setDialog(null)} onSaved={() => { setDialog(null); onChanged?.(); }} />}
    {dialog === "off" && <Dialog open title={t("appAddresses.rows.offTitle", { app: row.name })}
      description={[t("appAddresses.rows.changeWarning"),
        row.handMadeHostnames.length > 0 && t("appAddresses.rows.handMadeKeepWorking")].filter(Boolean).join(" ")}
      returnFocus={trigger}
      onOpenChange={(open) => { if (!open && !busy) setDialog(null); }}
      actions={<>
        <Button disabled={busy} onClick={() => setDialog(null)}>{t("common.cancel")}</Button>
        <Button disabled={busy} variant="danger" onClick={() => void setEnabled(false)}>
          {t(busy ? "appAddresses.saving" : "appAddresses.rows.turnOff")}
        </Button>
      </>}>
      {action.error && <p role="alert">{action.error}</p>}
    </Dialog>}
  </>;
}
