import { createContext, type ReactNode, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { AppPresenceDto } from "@/api/appJobs";
import { type AppDto, appsApi } from "@/api/apps";
import { usePresence } from "@/lib/appJobs/usePresence";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";

/** One app icon: an installed app (`app`) or one still being installed (`app` null, a ghost); `live` is its presence now. */
export type AppIconEntry = { appId: string; app: AppDto | null; live: AppPresenceDto | null };

const AppIcons = createContext<readonly AppIconEntry[] | null>(null);

/** Loads installed apps for the signed-in shell and shares the icon list across its views. */
export function AppIconsProvider({ children }: { children: ReactNode }) {
  const [list, setList] = useState<AppDto[] | null>(null);
  const presence = usePresence();
  const pending = useRef<AbortController | null>(null);
  const reload = useCallback(() => {
    pending.current?.abort();
    const request = new AbortController();
    pending.current = request;
    void appsApi.overview(request.signal).then(
      ({ apps }) => { if (!request.signal.aborted) setList(apps); },
      () => undefined, // Keep the last list until the next app event can refresh it.
    );
  }, []);
  useEffect(() => {
    reload();
    return () => pending.current?.abort();
  }, [reload]);
  useReloadOnAppChanges(reload);

  const icons = useMemo(() => {
    if (!list) return null;
    const live = new Map(presence.apps.map((entry) => [entry.appId, entry]));
    const ghosts = presence.apps.filter((entry) => entry.ghost && !list.some((app) => app.id === entry.appId));
    return [...list.map((app) => ({ appId: app.id, app, live: live.get(app.id) ?? null })), ...ghosts.map((entry) => ({ appId: entry.appId, app: null, live: entry }))];
  }, [list, presence.apps]);

  return <AppIcons value={icons}>{children}</AppIcons>;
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
