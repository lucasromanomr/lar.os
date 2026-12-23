import { createContext, useContext, useEffect, useMemo, useState } from "react";
import { jobsApi, type AppUpdateDto } from "@/api/appJobs";
import { appsApi, type AppsOverviewDto } from "@/api/apps";
import { useAsync } from "@/lib/useAsync";
import { notifyAppsChanged } from "./appEvents";

let latest: AppsOverviewDto | undefined;

/** The current shell inventory for synchronous actions such as shortcut activation. */
export function currentAppsOverview(): AppsOverviewDto | undefined {
  return latest;
}

type Result = { data?: AppsOverviewDto; failed: boolean; version: number };
type Overview = Result & { refreshing: boolean; reload: () => void; updates: () => Promise<AppUpdateDto[]> };

/** One overview per signed-in shell, including windows that are already open. */
export const AppsOverview = createContext<Overview>({ version: 0, failed: false, refreshing: true, reload: notifyAppsChanged, updates: () => jobsApi.updates() });

/** Owned by the shell. A new version cancels any earlier read but keeps the last good data. */
export function useLoadApps(version: number): Overview {
  useEffect(() => () => { latest = undefined; }, []);
  const [result, setResult] = useState<Result>({ version: -1, failed: false });
  useEffect(() => {
    const request = new AbortController();
    void appsApi.overview(request.signal).then(
      (data) => { if (!request.signal.aborted) { latest = data; setResult({ data, version, failed: false }); } },
      () => { if (!request.signal.aborted) setResult((last) => ({ ...last, version, failed: true })); },
    );
    return () => request.abort();
  }, [version]);

  // A page can recover without a Docker event. Recheck the same shared state
  // briefly after a slow start, without installing a permanent polling loop.
  const pendingPages = result.data?.apps.filter((app) => app.presence === "unavailable").map((app) => app.id).join(",");
  useEffect(() => {
    if (!pendingPages) return;
    let remaining = 6;
    const retry = window.setInterval(() => {
      if (!document.hidden) notifyAppsChanged();
      if (--remaining === 0) window.clearInterval(retry);
    }, 5000);
    return () => window.clearInterval(retry);
  }, [pendingPages]);

  // Only Store and Apps need the update list. Share their simultaneous refresh without
  // introducing a request at sign-in, or keeping a stale update list after the windows close.
  const offers = useMemo(() => {
    let pending: Promise<AppUpdateDto[]> | undefined;
    return { version, updates: () => pending ??= jobsApi.updates().finally(() => { pending = undefined; }) };
  }, [version]);
  return useMemo(() => ({
    ...result, ...offers, refreshing: result.version !== offers.version, reload: notifyAppsChanged,
  }), [result, offers]);
}

/** The current overview. Reloading from one window also refreshes all the others. */
export function useAppsOverview() {
  return useContext(AppsOverview);
}

/** Update offers for the current installed apps. Discard offers as soon as the list changes. */
export function useAppUpdates() {
  const { version, updates } = useAppsOverview();
  return useAsync(String(version), updates);
}
