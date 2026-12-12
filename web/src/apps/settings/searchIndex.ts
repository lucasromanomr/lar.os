import type { MessageKey } from "@/i18n";

// Localized group labels only. Do not fetch or render pages to search them.
export const SECTION_KEYS: Readonly<Record<string, readonly MessageKey[]>> = {
  users: ["groups.title", "homeUsage.title"],
  account: [
    "settings.account.profile",
    "settings.account.security",
    "settings.account.sessions",
  ],
  activity: [
    "settings.activity.list",
  ],
  advanced: [
    "settings.advanced.appLogs",
    "settings.advanced.diagnostics",
    "settings.advanced.dns",
    "settings.advanced.factoryReset",
    "settings.advanced.ssh",
    "settings.advanced.systemLogs",
    "settings.advanced.transfer",
  ],
  api: [
    "settings.api.mcp",
    "settings.api.requests",
    "settings.api.tokens",
  ],
  appearance: [
    "settings.appearance.theme",
    "settings.appearance.accent",
    "settings.appearance.desktop",
    "settings.appearance.motion",
    "settings.appearance.density",
    "settings.appearance.font",
    "settings.appearance.iconPack",
    "settings.appearance.iconSize",
    "wallpaper.title",
  ],
  automations: [
    "settings.automations.list",
  ],
  backups: [
    "settings.backups.plans",
    "settings.backups.recovery.title",
  ],
  docker: [
    "settings.docker.auto",
    "settings.docker.choose",
  ],
  energy: [
    "settings.energy.power",
    "settings.energy.schedule",
    "settings.energy.tariff",
    "settings.energy.wol",
    "settings.energy.ups",
  ],
  files: [
    "files.prefs.acceleration",
    "files.prefs.folders",
    "files.recents.title",
    "files.prefs.behaviour",
    "files.prefs.search",
    "files.prefs.player",
  ],
  general: [
    "settings.thisServer",
    "settings.hardware",
    "settings.general.update",
    "settings.general.timezone",
    "settings.language",
  ],
  network: [
    "settings.network.connections",
    "settings.network.wifi",
    "settings.network.primary",
  ],
  notifications: [
    "settings.notifications.channels",
    "settings.notifications.mail",
    "settings.notifications.quiet",
  ],
  remote: [
    "settings.remote.domain",
    "settings.remote.local",
    "settings.remote.tailscale",
    "settings.remote.tunnel",
    "settings.remote.ddns",
    "settings.remote.wireguard",
    "settings.remote.expose",
    "settings.remote.publications",
  ],
  sharing: [
    "settings.sharing.tm",
    "settings.sharing.shares",
    "settings.sharing.password",
    "settings.sharing.samba",
  ],
  storage: [
    "settings.storage.alerts",
    "settings.storage.remote",
  ],
};
