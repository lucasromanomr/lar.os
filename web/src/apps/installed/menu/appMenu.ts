// Which entries an app's context menu offers, and which are available right now.
import type { AppDto } from "@/api/apps";
import type { MessageKey } from "@/i18n";
import type { AppSettingsSection } from "../openAppSettings";
import { primaryAction } from "../status";

export type AppMenuAction =
  | { kind: "open" }
  | { kind: "lifecycle"; action: "start" | "stop" | "restart" }
  | { kind: "settings"; section: AppSettingsSection }
  | { kind: "update" }
  | { kind: "remove" };

export type AppMenuEntry = { key: MessageKey; action: AppMenuAction; disabled: boolean; danger?: boolean } | "separator";

export type AppMenuState = {
  /** The app's web page, when it has one. */
  url: string | null;
  /** The store or the image registry has something newer. */
  updatable: boolean;
  /** A job runs for the app, or Docker is not reachable: nothing may change it now. */
  locked: boolean;
};

/** Open, Start/Stop, Restart, Settings, Edit Compose, Logs, Update (when there is one) and Uninstall. */
export function appMenuEntries(app: AppDto, { url, updatable, locked }: AppMenuState): AppMenuEntry[] {
  const main = primaryAction(app.status);
  const entries: AppMenuEntry[] = [{ key: "installed.open", action: { kind: "open" }, disabled: url === null }, "separator"];
  if (main) entries.push({ key: main === "start" ? "installed.start" : "installed.stop", action: { kind: "lifecycle", action: main }, disabled: locked });
  entries.push(
    { key: "installed.restart", action: { kind: "lifecycle", action: "restart" }, disabled: locked || app.status === "missing" },
    "separator",
    { key: "installed.menu.settings", action: { kind: "settings", section: "general" }, disabled: false },
    { key: "installed.menu.compose", action: { kind: "settings", section: "compose" }, disabled: false },
    { key: "installed.logs", action: { kind: "settings", section: "logs" }, disabled: false },
  );
  if (updatable) entries.push("separator", { key: "installed.updateBadge", action: { kind: "update" }, disabled: locked });
  entries.push("separator", { key: "installed.menu.uninstall", action: { kind: "remove" }, disabled: locked, danger: true });
  return entries;
}
