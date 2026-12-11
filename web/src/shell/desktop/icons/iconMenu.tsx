import { CircleMinus, ExternalLink, EyeOff, FileText, PanelBottom } from "@/design/icons";
import type { AppDto } from "@/api/apps";
import type { Link } from "@/api/links";
import { requestOpenApp } from "@/apps/openRequests";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import type { MenuItem } from "@/design";
import { t } from "@/i18n";
import { appMenuItems, openAppPage } from "@/lib/appMenu";
import { serverUrl } from "@/lib/serverUrl/serverAddresses";
import { linkMenuItems } from "../../common/links/LinkMenu";
import { setOnDesk } from "./deskStore";
import type { PlacedApp } from "./useDesktopIcons";

/**
 * What a click on a desktop icon does: a link opens its address in a new tab, a system app its
 * window, an installed app its page (or, while it installs, its live log).
 */
export function openIcon(icon: PlacedApp): void {
  if (icon.link) window.open(serverUrl(icon.link.url), "_blank", "noopener,noreferrer");
  else if (icon.system) requestOpenApp(icon.system.id);
  else if (icon.entry.app) openAppPage(icon.entry.app);
  else openAppSettings(icon.entry.appId, "joblog");
}

type Dock = { kept: readonly string[]; toggle: (id: string) => void };

/**
 * A desktop icon's actions (a link has its own: open, edit, remove): the app's own (an installed app's full menu, or Open), then keep it
 * in or take it out of the Dock, and take it off the desk (the app itself stays).
 */
export function iconMenu(icon: PlacedApp, dock: Dock, onRemove: (app: AppDto) => void, onEditLink: (link: Link) => void): MenuItem[] {
  if (icon.link) return linkMenuItems(icon.link, onEditLink);
  const { deskId, system, entry } = icon;
  const own: MenuItem[] = system
    ? [{ label: t("dock.open"), icon: <ExternalLink />, onSelect: () => openIcon(icon) }]
    : entry.app
      ? appMenuItems(entry.app, { onRemove })
      : [{ label: t("appMenu.installLog"), icon: <FileText />, onSelect: () => openIcon(icon) }];
  return [
    ...own,
    { kind: "separator" },
    dock.kept.includes(deskId)
      ? { label: t("home.removeFromDock"), icon: <CircleMinus />, onSelect: () => dock.toggle(deskId) }
      : { label: t("dock.keep"), icon: <PanelBottom />, onSelect: () => dock.toggle(deskId) },
    { label: t("desktop.removeIcon"), icon: <EyeOff />, onSelect: () => setOnDesk(deskId, false) },
  ];
}
