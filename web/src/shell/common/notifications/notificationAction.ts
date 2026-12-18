// Where a notification leads: the place it is about, picked from its code and params alone.
import type { NotificationDto } from "@/api/generated/NotificationDto";
import { openFilesAt } from "@/apps/files/openFilesAt";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { requestOpenApp } from "@/apps/openRequests";
import { openSettingsPage } from "@/apps/settings/navigation";
import { type MessageKey, t } from "@/i18n";

/** A place a notification can open. */
export type NotificationTarget =
  | { kind: "settings"; page: string; place: MessageKey }
  | { kind: "app"; appId?: string }
  | { kind: "monitor" }
  | { kind: "files"; dir: string };

const settings = (page: string, place: MessageKey): NotificationTarget => ({ kind: "settings", page, place });

/** Codes that always open the same Settings page. */
const PAGES: ReadonlyArray<[RegExp, NotificationTarget]> = [
  [/^(disk_health_|automation_disk_high$)/, settings("storage", "settings.storage")],
  [/^home_space_high$/, settings("users", "settings.users")],
  [/^(automation_failed$|archive_)/, settings("automations", "settings.automations")],
  [/^backup_/, settings("backups", "settings.backups")],
  [/^ddns_failed$/, settings("remote", "settings.remote")],
  [/^agent_approval_requested$/, settings("api", "settings.api")],
  [/^ups_/, settings("energy", "settings.energy")],
  [/^automation_(cpu|memory|temperature)_high$/, { kind: "monitor" }],
];

/** The place `n` is about, or `null` when there is nothing to open (a removed app, a test...). */
export function notificationTarget(n: Pick<NotificationDto, "code" | "params">): NotificationTarget | null {
  const { code, params } = n;
  if (code === "app_job_removed") return null;
  if (code.startsWith("app_job_")) return { kind: "app", appId: params.app_id };
  if (code === "automation_app_down") return { kind: "app", appId: params.app };
  if (code === "file_request_received") return params.folder ? { kind: "files", dir: params.folder } : null;
  return PAGES.find(([pattern]) => pattern.test(code))?.[1] ?? null;
}

/** "Open Backups", "Open Files"...: the words the center shows for `target`. */
export function targetLabel(target: NotificationTarget): string {
  const place: Record<Exclude<NotificationTarget["kind"], "settings">, MessageKey> = {
    app: "apps.installed",
    monitor: "apps.monitor",
    files: "apps.files",
  };
  const key = target.kind === "settings" ? target.place : place[target.kind];
  return t("notifications.action.open", { place: t(key) });
}

/** Opens `target`, bringing its window forward. */
export function openTarget(target: NotificationTarget): void {
  switch (target.kind) {
    case "settings":
      openSettingsPage(target.page);
      requestOpenApp("settings");
      return;
    case "app":
      if (target.appId) openAppSettings(target.appId);
      else requestOpenApp("installed");
      return;
    case "monitor":
      requestOpenApp("monitor");
      return;
    case "files":
      openFilesAt(target.dir);
  }
}
