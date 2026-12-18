// Opening the Apps window straight at one app's settings, for the desktop icon's context menu.
import { useSyncExternalStore } from "react";
import { requestOpenApp } from "../openRequests";

/**
 * Parts of an app's page that can be opened directly: a settings page, the container logs, or
 * `joblog`, the live log of the job running on it (also for an app still being installed).
 */
export type AppSettingsSection = "general" | "runtime" | "protection" | "dependencies" | "imageTags" | "ports" | "env" | "volumes" | "labels" | "compose" | "logs" | "joblog";

/** The latest request; `seq` tells two requests for the same place apart. */
export type AppSettingsTarget = { appId: string; section: AppSettingsSection | undefined; seq: number };

let target: AppSettingsTarget | null = null;
const listeners = new Set<() => void>();

/** Opens the Apps window at app `appId`, scrolled to `section` when given. */
export function openAppSettings(appId: string, section?: AppSettingsSection): void {
  target = { appId, section, seq: (target?.seq ?? 0) + 1 };
  for (const listener of listeners) listener();
  requestOpenApp("installed");
}

/** Backgrounding a log keeps its app selected, even when the installation has yet to finish. */
export function dismissJobLog(seq: number): void {
  if (target?.seq !== seq || target.section !== "joblog") return;
  target = { ...target, section: undefined };
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** The latest `openAppSettings` request, or `null` before the first. */
export function useAppSettingsTarget(): AppSettingsTarget | null {
  return useSyncExternalStore(subscribe, () => target, () => target);
}
