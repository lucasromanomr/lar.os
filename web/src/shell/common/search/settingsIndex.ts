// The options inside each Settings page, so the global search finds "Time zone" or "SSH" and
// opens the page that holds it. Labels reuse the keys the pages show, so the search and the
// page always say the same thing. Adding an option to a page: one key in its list here.

import type { SettingsPage } from "@/apps/settings/pages";
import { t, type MessageKey } from "@/i18n";
import type { Command } from "./commands";

/** Option labels per Settings page id. */
export const SETTING_OPTIONS: Readonly<Record<string, readonly MessageKey[]>> = {
  account: ["settings.account.name", "settings.account.photo", "settings.account.password.change", "settings.account.twoFactor", "settings.account.sessions"],
  general: ["settings.general.name", "settings.general.timezone", "settings.language", "settings.general.update", "settings.general.channel"],
  network: ["settings.network.wifi", "settings.network.primary", "settings.network.connections", "settings.network.join.hiddenTitle"],
  remote: [
    "settings.remote.tailscale.title",
    "settings.remote.expose",
    "settings.remote.tunnel.title",
    "settings.remote.publications",
    "settings.remote.domain.title",
    "settings.remote.domain.certificate",
    "settings.remote.local.title",
  ],
  sharing: ["settings.sharing.shares", "settings.sharing.samba", "settings.sharing.tm", "settings.sharing.password"],
  storage: ["settings.storage.health", "settings.storage.alerts", "settings.storage.remote", "settings.storage.form.addTitle"],
  docker: ["settings.docker.auto.title", "settings.docker.category.images", "settings.docker.category.buildCache"],
  energy: ["settings.energy.usage", "settings.energy.tariff", "settings.energy.schedule", "settings.energy.wol", "settings.energy.restart", "settings.energy.shutdown"],
  users: ["settings.users.add"],
  advanced: [
    "settings.advanced.ssh.server",
    "settings.advanced.dns.servers",
    "settings.advanced.systemLogs",
    "settings.advanced.appLogs",
    "settings.advanced.diagnostics.report",
    "settings.advanced.diagnostics.restart",
    "settings.advanced.factoryReset",
  ],
  files: ["files.prefs.view", "files.prefs.sort", "files.prefs.showHidden", "files.prefs.confirmTrash", "files.prefs.index", "files.prefs.player", "files.prefs.acceleration"],
  appearance: [
    "settings.appearance.theme",
    "settings.appearance.accent",
    "wallpaper.title",
    "settings.appearance.iconSize",
    "settings.appearance.iconPack",
    "settings.appearance.font",
    "settings.appearance.density",
    "settings.appearance.animations",
    "settings.appearance.reduceTransparency",
    "settings.appearance.dockMagnification",
  ],
};

/** One command per option of the pages the user may open; it opens the option's page. */
export function settingOptionCommands(pages: readonly SettingsPage[], openSettings: (pageId: string) => void): Command[] {
  return pages.flatMap((page) => {
    const pageTitle = t(page.titleKey);
    return (SETTING_OPTIONS[page.id] ?? []).map((key) => ({
      id: `option:${page.id}:${key}`,
      kind: "setting" as const,
      title: t(key),
      subtitle: t("palette.inSettings", { page: pageTitle }),
      keywords: [pageTitle, t("apps.settings")],
      icon: page.icon,
      tone: page.tone,
      run: () => openSettings(page.id),
    }));
  });
}
