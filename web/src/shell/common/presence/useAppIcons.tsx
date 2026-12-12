import { createContext, type ReactNode, useContext, useMemo } from "react";
import type { AppPresenceDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { usePresence } from "@/lib/appJobs/usePresence";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { AppsOverview, useLoadApps } from "@/lib/appJobs/useAppsOverview";
import { activePresence } from "@/lib/appJobs/presence";

/** An installed app or an installation in progress (app is null until committed). */
export type AppIconEntry = { appId: string; app: AppDto | null; live: AppPresenceDto | null };

const AppIcons = createContext<readonly AppIconEntry[] | null>(null);

/** Shares installed apps and their live icons throughout the signed-in session. */
export function AppIconsProvider({ children }: { children: ReactNode }) {
  const { jobs, appsVersion } = useAppEvents();
  const overview = useLoadApps(appsVersion);
  const presence = usePresence();
  const list = overview.data?.apps;
  const icons = useMemo(() => {
    if (!list) return null;
    const live = activePresence(presence.apps, jobs, overview.refreshing);
    const entries: AppIconEntry[] = list.map((app) => {
      const entry = live.get(app.id) ?? null;
      live.delete(app.id);
      return { appId: app.id, app, live: entry };
    });
    for (const entry of live.values()) {
      if (entry.ghost) entries.push({ appId: entry.appId, app: null, live: entry });
    }
    return entries;
  }, [list, presence.apps, jobs, overview.refreshing]);

  return <AppsOverview value={overview}><AppIcons value={icons}>{children}</AppIcons></AppsOverview>;
}

/** Every installed app and installation ghost, or `null` while the first overview loads. */
export function useAppIcons(): readonly AppIconEntry[] | null {
  return useContext(AppIcons);
}

/** What an icon shows: its name, picture, presence and progress. */
export function iconFacts({ appId, app, live }: AppIconEntry) {
  return {
    name: app?.name ?? live?.appName ?? appId,
    src: app?.icon ?? live?.appIcon ?? undefined,
    presence: live?.presence ?? app?.presence ?? "installing",
    progress: live ? live.progress : (app?.progress ?? null),
    ghost: app === null,
  };
}
