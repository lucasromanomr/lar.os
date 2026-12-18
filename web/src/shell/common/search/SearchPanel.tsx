import { useMemo, useState } from "react";
import { type AppDto, appsApi } from "@/api/apps";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { visibleApps } from "@/apps/registry";
import { openSettingsPage } from "@/apps/settings/navigation";
import { chooseAppearance } from "@/design/theme/appearance";
import { t } from "@/i18n";
import { openAppPage } from "@/lib/appMenu";
import { notifyAppsChanged } from "@/lib/appJobs/appEvents";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useLinks } from "../links/linksStore";
import { type AppActions, installedCommands, linkCommands } from "./appCommands";
import { buildCommands } from "./commands";
import { type ResultGroup, CommandPalette } from "./CommandPalette";
import { rank } from "./rank";
import { useRemoteSearch } from "./useRemoteSearch";

/** What the search needs from the shell around it. */
export type SearchShell = {
  openApp: (id: string) => void;
  /** Only the desktop has Mission Control. */
  showMissionControl?: () => void;
  signOut: () => void;
};

const NO_APPS: readonly AppDto[] = [];

const APP_ACTIONS: AppActions = {
  open: openAppPage,
  act: (app, action) => void appsApi.act(app.id, action).then(notifyAppsChanged).catch(() => undefined),
  settings: openAppSettings,
};

/**
 * The open search: what is on this device (ranked as you type), then Store apps and files from
 * the server once typing pauses. Mounted only while open, so every search starts empty and the
 * installed apps are fresh.
 */
export function SearchPanel({ shell, onClose }: { shell: SearchShell; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const { openApp, showMissionControl, signOut } = shell;
  const managesApps = visibleApps().some((app) => app.id === "installed");
  const overview = useAppsOverview();
  const { jobs } = useAppEvents();
  const installed = managesApps && overview.data ? overview.data.apps : NO_APPS;
  const { links } = useLinks();
  const local = useMemo(() => {
    const openSettings = (pageId: string) => {
      openSettingsPage(pageId);
      openApp("settings");
    };
    const system = buildCommands({ openApp, openSettings, setTheme: (theme) => chooseAppearance({ theme }), showMissionControl, signOut });
    // Installed apps go right after the system apps, so an empty search shows apps first.
    const apps = managesApps ? installedCommands(installed, APP_ACTIONS, jobs) : [];
    return [...system.filter((c) => c.kind === "app"), ...apps, ...linkCommands(links), ...system.filter((c) => c.kind !== "app")];
  }, [openApp, showMissionControl, signOut, installed, links, jobs, managesApps]);
  const remote = useRemoteSearch(query, installed, managesApps ? jobs : undefined);
  const groups: ResultGroup[] = [
    { id: "local", items: rank(local, query) },
    { id: "store", label: t("palette.group.store"), items: remote.store },
    { id: "files", label: t("palette.group.files"), items: remote.files },
  ];
  return <CommandPalette onOpenChange={(open) => !open && onClose()} query={query} onQuery={setQuery} groups={groups} loading={remote.loading} />;
}
