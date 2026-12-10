import { useMemo } from "react";
import type { AppPresenceDto } from "@/api/appJobs";
import { type AppDto, appsApi } from "@/api/apps";
import { usePresence } from "@/lib/appJobs/usePresence";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAsync } from "@/lib/useAsync";

/** One app icon: an installed app (`app`) or one still being installed (`app` null, a ghost); `live` is its presence now. */
export type AppIconEntry = { appId: string; app: AppDto | null; live: AppPresenceDto | null };

/**
 * Every installed app plus a ghost for each app being installed, for the desktop and the
 * home screen: the list follows app events, so an install shows up at once. `null` until the
 * first load.
 */
export function useAppIcons(): AppIconEntry[] | null {
  const apps = useAsync("desktop:apps", appsApi.overview);
  useReloadOnAppChanges(apps.reload);
  const presence = usePresence();
  const list = apps.data?.apps;
  return useMemo(() => {
    if (!list) return null;
    const live = new Map(presence.apps.map((entry) => [entry.appId, entry]));
    const ghosts = presence.apps.filter((entry) => entry.ghost && !list.some((app) => app.id === entry.appId));
    return [...list.map((app) => ({ appId: app.id, app, live: live.get(app.id) ?? null })), ...ghosts.map((entry) => ({ appId: entry.appId, app: null, live: entry }))];
  }, [list, presence.apps]);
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
