import { Boxes } from "@/design/icons";
import type { ReactNode } from "react";
import { findApp } from "@/apps/registry";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { AppIcon } from "@/design";
import { t } from "@/i18n";
import { openAppPage } from "@/lib/appMenu";
import { PresenceIcon } from "../../common/presence/PresenceIcon";
import { type AppIconEntry, iconFacts, useAppIcons } from "../../common/presence/useAppIcons";
import { INSTALLED } from "./dockStore";

/**
 * One Dock icon. A system app opens in a window (no `open`: the Dock manages it); an installed
 * app opens its own page (or, while it installs, its install log) and never shows as running.
 */
export type DockEntry = { id: string; title: string; picture: ReactNode; open?: () => void };

/** The entries for `ids`, in order; ids of apps that are gone (or not loaded yet) are skipped. */
export function useDockEntries(ids: readonly string[]): DockEntry[] {
  const installed = useAppIcons() ?? [];
  return ids.flatMap((id) => {
    const entry = id.startsWith(INSTALLED) ? installedEntry(id, installed) : systemEntry(id);
    return entry ? [entry] : [];
  });
}

function systemEntry(id: string): DockEntry | null {
  const app = findApp(id);
  if (!app) return null;
  return { id, title: t(app.titleKey), picture: <AppIcon icon={app.icon} tone={app.tone} size={48} /> };
}

function installedEntry(id: string, icons: readonly AppIconEntry[]): DockEntry | null {
  const icon = icons.find((entry) => entry.appId === id.slice(INSTALLED.length));
  if (!icon) return null;
  const facts = iconFacts(icon);
  const { app, appId } = icon;
  return {
    id,
    title: facts.name,
    picture: (
      <PresenceIcon presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>
        <AppIcon icon={Boxes} tone="indigo" size={48} src={facts.src} />
      </PresenceIcon>
    ),
    open: () => (app ? openAppPage(app) : openAppSettings(appId, "joblog")),
  };
}
