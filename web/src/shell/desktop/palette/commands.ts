// What the ⌘K palette can do: open an app, open a Settings page, or run a quick action.
// Built from the app registry and the Settings page list, so new apps and pages show up alone.

import type { IconComponent } from "@/design/icons";
import { LogOut, Moon, PanelsTopLeft, Sun, SunMoon } from "@/design/icons";
import { visibleApps } from "@/apps/registry";
import { visiblePages } from "@/apps/settings/pages";
import type { Tone } from "@/design";
import type { Theme } from "@/design/theme/appearance";
import { t } from "@/i18n";
import type { Searchable } from "./rank";

export type CommandKind = "app" | "setting" | "action";

export type Command = Searchable & {
  id: string;
  kind: CommandKind;
  icon: IconComponent;
  tone: Tone;
  run: () => void;
};

/** What commands need from the desktop. */
export type CommandContext = {
  openApp: (id: string) => void;
  openSettings: (pageId: string) => void;
  setTheme: (theme: Theme) => void;
  showMissionControl: () => void;
  signOut: () => void;
};

const THEME_ACTIONS: ReadonlyArray<{ theme: Theme; icon: IconComponent; tone: Tone }> = [
  { theme: "light", icon: Sun, tone: "yellow" },
  { theme: "dark", icon: Moon, tone: "indigo" },
  { theme: "auto", icon: SunMoon, tone: "graphite" },
];

/** Apps first, then Settings pages, then actions: the order shown for an empty query. */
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
  const settings: Command[] = visiblePages().map((page) => ({
    id: `setting:${page.id}`,
    kind: "setting",
    title: t(page.titleKey),
    keywords: [t("apps.settings"), page.id],
    icon: page.icon,
    tone: page.tone,
    run: () => ctx.openSettings(page.id),
  }));
  const themes: Command[] = THEME_ACTIONS.map(({ theme, icon, tone }) => ({
    id: `theme:${theme}`,
    kind: "action",
    title: t(`palette.theme.${theme}`),
    keywords: [t("settings.appearance"), t("palette.keyword.theme")],
    icon,
    tone,
    run: () => ctx.setTheme(theme),
  }));
  const mission: Command = {
    id: "mission-control",
    kind: "action",
    title: t("mission.title"),
    keywords: [t("palette.keyword.windows")],
    icon: PanelsTopLeft,
    tone: "blue",
    run: ctx.showMissionControl,
  };
  const signOut: Command = {
    id: "sign-out",
    kind: "action",
    title: t("palette.signOut"),
    keywords: [t("palette.keyword.logout")],
    icon: LogOut,
    tone: "red",
    run: ctx.signOut,
  };
  return [...apps, ...settings, mission, ...themes, signOut];
}
