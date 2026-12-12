import { Boxes } from "@/design/icons";
import { useCallback } from "react";
import { appsApi } from "@/api/apps";
import { AppIcon, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { useResource } from "../useResource";

/**
 * One row per installed app; a row opens the Apps window at that app's logs, where reading,
 * following and downloading them already live.
 */
export function AppLogsGroup() {
  const load = useCallback(() => appsApi.overview(), []);
  const overview = useResource(load);
  const apps = overview.data?.apps ?? [];
  const footer = overview.failed
    ? t("settings.advanced.appLogs.failed")
    : overview.data && apps.length === 0
      ? t("settings.advanced.appLogs.empty")
      : t("settings.advanced.appLogs.hint");
  return (
    <ListGroup anchor="settings.advanced.appLogs" title={t("settings.advanced.appLogs")} footer={footer}>
      {apps.map((app) => (
        <ListRow key={app.id}
          leading={<AppIcon icon={Boxes} tone="indigo" size={30} src={app.icon ?? undefined} />}
          title={app.name}
          onClick={() => openAppSettings(app.id, "logs")} />
      ))}
    </ListGroup>
  );
}
