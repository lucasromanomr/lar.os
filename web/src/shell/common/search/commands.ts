// What the global search finds on this device without asking the server: system apps,
// Settings pages and options, installed apps with their actions, links and quick actions.
// Built from the app registry, the Settings page list and the shell's own stores, so new apps,
// pages and links show up alone.

import type { JobDto } from "@/api/appJobs";
import type { IconComponent } from "@/design/icons";
import { LogOut, Moon, PanelsTopLeft, Sun, SunMoon } from "@/design/icons";
import { visibleApps } from "@/apps/registry";
import { visiblePages } from "@/apps/settings/pages";
import type { Tone } from "@/design";
import type { Theme } from "@/design/theme/appearance";
import { t } from "@/i18n";
import type { Searchable } from "./rank";
import { settingOptionCommands } from "./settingsIndex";

/** What a result is, shown on its right and used to group results. */
export type CommandKind = "app" | "installed" | "setting" | "action" | "link" | "store" | "folder" | "file";

export type Command = Searchable & {
  id: string;
  kind: CommandKind;
  icon: IconComponent;
  tone: Tone;
  /** A picture (an app's logo) shown instead of the glyph when it loads. */
  src?: string | null;
  /** An active job to show over the app icon. */
  job?: JobDto;
  /** A second line: the Settings page of an option, the folder of a file, a link's address. */
  subtitle?: string;
  run: () => void;
};

/** What commands need from the shell. */
export type CommandContext = {
  openApp: (id: string) => void;
  openSettings: (pageId: string) => void;
  setTheme: (theme: Theme) => void;
  /** Only the desktop has Mission Control. */
  showMissionControl?: () => void;
  signOut: () => void;
};

const THEME_ACTIONS: ReadonlyArray<{ theme: Theme; icon: IconComponent; tone: Tone }> = [
  { theme: "light", icon: Sun, tone: "yellow" },
  { theme: "dark", icon: Moon, tone: "indigo" },
  { theme: "auto", icon: SunMoon, tone: "graphite" },
];

/** System apps first, then Settings pages and options, then actions: the order of an empty search. */
export function buildCommands(ctx: CommandContext): Command[] {
  const apps: Command[] = visibleApps().map((app) => ({
    id: `app:${app.id}`,
    kind: "app",
    title: t(app.titleKey),
    keywords: [app.id],
    icon: app.icon,
    tone: app.tone,
    run: () => ctx.openApp(app.id),
  }));
  const pages = visiblePages();
  const settings: Command[] = pages.map((page) => ({
    id: `setting:${page.id}`,
    kind: "setting",
    title: t(page.titleKey),
    keywords: [t("apps.settings"), page.id],
    icon: page.icon,
    tone: page.tone,
    run: () => ctx.openSettings(page.id),
  }));
  return [...apps, ...settings, ...settingOptionCommands(pages, ctx.openSettings), ...actionCommands(ctx)];
}

/** Mission Control (desktop only), the three appearances and sign out. */
function actionCommands(ctx: CommandContext): Command[] {
  const { showMissionControl } = ctx;
  const mission: Command[] = showMissionControl
    ? [{ id: "mission-control", kind: "action", title: t("mission.title"), keywords: [t("palette.keyword.windows")], icon: PanelsTopLeft, tone: "blue", run: showMissionControl }]
    : [];
  const themes: Command[] = THEME_ACTIONS.map(({ theme, icon, tone }) => ({
    id: `theme:${theme}`,
    kind: "action",
    title: t(`palette.theme.${theme}`),
    keywords: [t("settings.appearance"), t("palette.keyword.theme")],
    icon,
    tone,
    run: () => ctx.setTheme(theme),
  }));
  const signOut: Command = {
    id: "sign-out",
    kind: "action",
    title: t("palette.signOut"),
    keywords: [t("palette.keyword.logout")],
    icon: LogOut,
    tone: "red",
    run: ctx.signOut,
  };
  return [...mission, ...themes, signOut];
}
