// The pages of an app's settings sheet, in the order the sheet lists them.
import type { MessageKey } from "@/i18n";
import type { AppSettingsSection } from "../openAppSettings";

/** Every section of the settings sheet: all of `AppSettingsSection` except the logs, which have their own views. */
export type SettingsPage = Exclude<AppSettingsSection, "logs" | "joblog">;

export const SETTINGS_PAGES: readonly SettingsPage[] = ["general", "runtime", "protection", "dependencies", "imageTags", "ports", "env", "volumes", "labels", "compose"];

/** Title of a page, as the sheet's list and the app's page show it. */
export function pageTitle(page: SettingsPage): MessageKey {
  if (page === "general") return "installed.defaults.overview";
  if (page === "runtime") return "installed.settings.runtime";
  if (page === "protection") return "installed.protection.title";
  return `installed.advanced.${page}`;
}

/** A request for a section of the sheet, or `null` for one that is not in it. */
export function asPage(section: AppSettingsSection | undefined): SettingsPage | null {
  return section && section !== "logs" && section !== "joblog" ? section : null;
}
