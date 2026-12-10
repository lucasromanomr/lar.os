// The context menu of an installed app, shared by its desktop icon and other app lists.
import { type AppAction, type AppDto, appsApi } from "@/api/apps";
import { primaryAction } from "@/apps/installed/status";
import type { MenuItem } from "@/design";
import { t } from "@/i18n";
import { appUrl } from "./appUrl";

/** Parts of the app's settings a menu item can open. */
export type AppSection = "general" | "ports" | "env" | "compose" | "logs";

export type AppMenuHandlers = {
  /** Opens the app's settings at a section. */
  onSettings: (app: AppDto, section: AppSection) => void;
  /** Asks before removing the app. */
  onRemove: (app: AppDto) => void;
};

/** Address of the app's web page, or null when it has none. */
export function appPage(app: AppDto): string | null {
  return appUrl(app.webPort, app.webPath, location.hostname);
}

export function openAppPage(app: AppDto): void {
  const url = appPage(app);
  if (url) window.open(url, "_blank", "noopener,noreferrer");
}

// shortcut: a failed start/stop shows no error here; the app's state in the list tells the story.
const act = (app: AppDto, action: AppAction) => () => void appsApi.act(app.id, action).catch(() => undefined);

export function appMenuItems(app: AppDto, { onSettings, onRemove }: AppMenuHandlers): MenuItem[] {
  const toggle = primaryAction(app.status);
  const section = (label: string, to: AppSection): MenuItem => ({ label, onSelect: () => onSettings(app, to) });
  return [
    { label: t("installed.open"), disabled: appPage(app) === null, onSelect: () => openAppPage(app) },
    { kind: "separator" },
    section(t("appMenu.settings"), "general"),
    section(t("appMenu.compose"), "compose"),
    section(t("appMenu.ports"), "ports"),
    section(t("appMenu.env"), "env"),
    section(t("installed.logs"), "logs"),
    { kind: "separator" },
    ...(toggle ? [{ label: t(toggle === "start" ? "installed.start" : "installed.stop"), onSelect: act(app, toggle) }] : []),
    { label: t("installed.restart"), disabled: toggle !== "stop", onSelect: act(app, "restart") },
    { kind: "separator" },
    { label: t("appMenu.remove"), danger: true, onSelect: () => onRemove(app) },
  ];
}
