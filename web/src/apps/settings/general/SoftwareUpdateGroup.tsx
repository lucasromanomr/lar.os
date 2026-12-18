import { useState } from "react";
import { CalendarClock, Tag } from "@/design/icons";
import type { SettingsDto } from "@/api/generated/SettingsDto";
import type { SettingsPatchDto } from "@/api/generated/SettingsPatchDto";
import { AppIcon, ListGroup, ListRow, Toggle } from "@/design";
import { t } from "@/i18n";
import { patchServerSettings } from "@/shell/common/serverSettings";
import { errorMessageKey } from "../errorMessage";
import styles from "./General.module.css";
import { LatestVersionRow } from "./LatestVersionRow";
import { UpdateChannelRow } from "./UpdateChannelRow";
import { statusErrorText } from "./updateLogic";
import { WebUpdateRow } from "./WebUpdateRow";
import { useUpdates } from "./useUpdates";

/**
 * "Software update": the running version, the channel, the newest version with its notes and
 * the buttons to check and install, and the nightly automatic install.
 */
export function SoftwareUpdateGroup({ settings, showTitle = true }: { settings: SettingsDto | null; showTitle?: boolean }) {
  const updates = useUpdates();
  const [saveError, setSaveError] = useState<string | null>(null);
  const { status } = updates;
  const [applied, setApplied] = useState<number | null>(null);
  // Restoring can remove the last offer. Keep the reload action until this page closes.
  const web = applied === null ? status?.web : { current: applied, available: null };
  const save = (change: SettingsPatchDto) => {
    setSaveError(null);
    patchServerSettings(change).then(updates.reload, (cause: unknown) => setSaveError(t(errorMessageKey(cause))));
  };
  const statusError = status?.state === "failed" && status.errorCode ? statusErrorText(status.errorCode, status.retryAt) : null;
  const error = saveError ?? updates.error ?? statusError;
  const autoTitle = t("settings.update.auto");
  return (
    <ListGroup anchor="settings.general.update" title={showTitle ? t("settings.general.update") : undefined} footer={error ? <span className={styles.error} role="alert">{error}</span> : t("settings.general.channel.hint")}>
      <ListRow leading={<AppIcon icon={Tag} tone="green" size={30} />} title={t("settings.update.current")} trailing={status?.currentVersion ?? __APP_VERSION__} />
      <UpdateChannelRow channel={settings?.updateChannel} onChange={(updateChannel) => save({ updateChannel })} />
      {status && <LatestVersionRow status={status} busy={updates.busy} onCheck={updates.check} onInstall={updates.install} />}
      {status && web && <WebUpdateRow web={web} onChange={setApplied}
        disabled={updates.busy !== null || (status.state !== "idle" && status.state !== "failed")} />}
      <ListRow leading={<AppIcon icon={CalendarClock} tone="purple" size={30} />} title={autoTitle} subtitle={t("settings.update.auto.hint")}
        trailing={<Toggle label={autoTitle} checked={settings?.autoInstallUpdates ?? false} disabled={!settings || status?.enabled === false} onChange={(autoInstallUpdates) => save({ autoInstallUpdates })} />} />
    </ListGroup>
  );
}
