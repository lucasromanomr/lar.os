// Which entries an installed app's context menu offers, and which are available right now.
import type { AppDto } from "@/api/apps";
import type { JobKindDto } from "@/api/generated/JobKindDto";
import type { AppSettingsSection } from "@/apps/installed/openAppSettings";
import { primaryAction } from "@/apps/installed/status";
import type { MessageKey } from "@/i18n";

export type AppMenuAction =
  | { kind: "open" }
  | { kind: "window" }
  | { kind: "browser" }
  | { kind: "tab" }
  | { kind: "lifecycle"; action: "start" | "stop" | "restart" }
  | { kind: "settings"; section: AppSettingsSection }
  | { kind: "update" }
  | { kind: "remove" };

export type AppMenuEntry = { key: MessageKey; action: AppMenuAction; disabled: boolean; danger?: boolean } | "separator";

export type AppMenuState = {
  /** The app's web page, when it has one. */
  url: string | null;
  /** The Open action can explain why no tunnel address is available. */
  explainOpen?: boolean;
  /** The store or the image registry has something newer. */
  updatable: boolean;
  /** A job runs for the app, or Docker is not reachable: nothing may change it now. */
  locked: boolean;
  /** The kind of the job running on the app, if any: its log gets an entry. */
  job?: JobKindDto | null;
};

const settings = (key: MessageKey, section: AppSettingsSection): AppMenuEntry => ({
  key,
  action: { kind: "settings", section },
  disabled: false,
});

/**
 * Open, Open in Window, Start/Stop, Restart, the settings pages, Logs, the running job's log (while one runs),
 * Update (when there is one) and Uninstall.
 */
export function appMenuEntries(app: AppDto, { url, updatable, locked, job, explainOpen }: AppMenuState): AppMenuEntry[] {
  const main = primaryAction(app.status);
  const entries: AppMenuEntry[] = [
    { key: "installed.open", action: { kind: "open" }, disabled: (url === null && !explainOpen) || Boolean(job) },
    // "Open" follows the app's setting; the second entry offers the other way.
    app.openInWindow
      ? { key: "appMenu.openInTab", action: { kind: "tab" }, disabled: url === null || Boolean(job) }
      : { key: "appMenu.openInWindow", action: { kind: "window" }, disabled: url === null || Boolean(job) },
    { key: "webPage.openInBrowser", action: { kind: "browser" }, disabled: url === null || Boolean(job) },
    "separator",
  ];
  if (main) entries.push({ key: main === "start" ? "installed.start" : "installed.stop", action: { kind: "lifecycle", action: main }, disabled: locked });
  entries.push(
    { key: "installed.restart", action: { kind: "lifecycle", action: "restart" }, disabled: locked || app.status === "missing" },
    "separator",
    settings("installed.menu.settings", "general"),
    settings("installed.menu.compose", "compose"),
    settings("appMenu.ports", "ports"),
    settings("appMenu.env", "env"),
    settings("installed.logs", "logs"),
  );
  if (job) entries.push(settings(job === "install" ? "appMenu.installLog" : "appMenu.jobLog", "joblog"));
  if (updatable) entries.push("separator", { key: "installed.updateBadge", action: { kind: "update" }, disabled: locked });
  entries.push("separator", { key: "installed.menu.uninstall", action: { kind: "remove" }, disabled: locked, danger: true });
  return entries;
}
