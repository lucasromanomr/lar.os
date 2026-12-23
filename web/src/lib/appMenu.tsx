// The context menu of an installed app, shared by its desktop icon and the Apps list.
import type { ReactNode } from "react";
import { jobsApi } from "@/api/appJobs";
import { type AppDto, appsApi } from "@/api/apps";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { openBrowserWindow } from "@/apps/web/destinations";
import { openInTab, openInWindow } from "@/apps/web/webWindows";
import type { MenuItem } from "@/design";
import { Activity, AppWindow, Code, Download, ExternalLink, FileText, KeyRound, Network, Play, RotateCw, Settings, Square, Trash2 } from "@/design/icons";
import { t, type MessageKey } from "@/i18n";
import { noteStarted, notifyAppsChanged, snapshot } from "@/lib/appJobs/appEvents";
import { activeJob } from "@/lib/appJobs/jobs";
import { queuedJob } from "@/lib/appJobs/queued";
import { type AppMenuAction, type AppMenuState, appMenuEntries } from "./appMenuEntries";
import { explainPublicApp, unavailablePublicApp } from "./PublicAppNotice";
import { appAddress } from "./serverUrl/serverAddresses";

export type AppMenuHandlers = Partial<Omit<AppMenuState, "url">> & {
  /** Asks before removing the app. */
  onRemove: (app: AppDto) => void;
  /** An action finished: reload what shows the app. */
  onChanged?: () => void;
  /** An action failed. */
  onFailed?: () => void;
  /** Starts the update another way (asking for approval first); without it the update starts at once. */
  onUpdate?: (app: AppDto) => void;
};

/** Address of the app's web page from this page's host (see `appOpenUrl`), or null when it has none. */
export function appPage(app: AppDto): string | null {
  if (app.presence === "unavailable" || app.presence === "preparing") return null;
  return app.status === "running" || app.status === "partial" ? appAddress(app) : null;
}

/** Opens the app's page: in a LarOS window when the app is set to, otherwise in a new tab. */
export function openAppPage(app: AppDto): void {
  if (activeJob(snapshot().jobs, app.id)) return openAppSettings(app.id, "joblog");
  if (unavailablePublicApp(app)) return explainPublicApp(app);
  const url = appPage(app);
  if (!url) return openAppSettings(app.id);
  if (app.openInWindow) openInWindow(app, url);
  else openInTab(url);
}

const ICONS: Partial<Record<MessageKey, ReactNode>> = {
  "installed.open": <ExternalLink aria-hidden="true" />,
  "appMenu.openInWindow": <AppWindow aria-hidden="true" />,
  "webPage.openInBrowser": <ExternalLink aria-hidden="true" />,
  "appMenu.openInTab": <ExternalLink aria-hidden="true" />,
  "installed.start": <Play aria-hidden="true" />,
  "installed.stop": <Square aria-hidden="true" />,
  "installed.restart": <RotateCw aria-hidden="true" />,
  "installed.menu.settings": <Settings aria-hidden="true" />,
  "installed.menu.compose": <Code aria-hidden="true" />,
  "appMenu.ports": <Network aria-hidden="true" />,
  "appMenu.env": <KeyRound aria-hidden="true" />,
  "installed.logs": <FileText aria-hidden="true" />,
  "appMenu.installLog": <Activity aria-hidden="true" />,
  "appMenu.jobLog": <Activity aria-hidden="true" />,
  "installed.updateBadge": <Download aria-hidden="true" />,
  "installed.menu.uninstall": <Trash2 aria-hidden="true" />,
};

const ignore = () => undefined;

export function appMenuItems(app: AppDto, handlers: AppMenuHandlers): MenuItem[] {
  const { onRemove, onChanged = notifyAppsChanged, onFailed = ignore } = handlers;
  const url = appPage(app);
  const run = (action: AppMenuAction) => {
    switch (action.kind) {
      case "open":
        return openAppPage(app);
      case "window":
        return url ? openInWindow(app, url) : undefined;
      case "browser":
        return url ? openBrowserWindow(url) : undefined;
      case "tab":
        return url ? openInTab(url) : undefined;
      case "lifecycle":
        return void appsApi.act(app.id, action.action).then(onChanged, onFailed);
      case "settings":
        return openAppSettings(app.id, action.section);
      case "update":
        if (handlers.onUpdate) return handlers.onUpdate(app);
        return void jobsApi.update(app.id).then((ticket) => noteStarted(queuedJob(ticket, "update")), onFailed);
      case "remove":
        return onRemove(app);
    }
  };
  // Callers that do not say (the desktop) get the job from the shared feed.
  const job = handlers.job !== undefined ? handlers.job : activeJob(snapshot().jobs, app.id)?.kind;
  const state = { url, explainOpen: unavailablePublicApp(app), updatable: handlers.updatable ?? false, locked: Boolean(job) || (handlers.locked ?? false), job };
  return appMenuEntries(app, state).map((entry) =>
    entry === "separator"
      ? { kind: "separator" }
      : { label: t(entry.key), icon: ICONS[entry.key], disabled: entry.disabled, danger: entry.danger, onSelect: () => run(entry.action) },
  );
}
