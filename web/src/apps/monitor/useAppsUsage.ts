import { useEffect, useState } from "react";
import { ApiError } from "@/api/client";
import { appsApi, type AppUsageDto } from "@/api/apps";
import { rateOf, type Rate, type Totals } from "./traffic";

/** Pause between the end of one reading and the start of the next. */
const PAUSE_MS = 2_000;

/** One app's reading: its usage now and its network speed since the reading before. */
export type AppUsageRow = { id: string; usage: AppUsageDto; rate: Rate | null };

/** What the Apps tab shows: rows once loaded, or why there are none. */
export type AppsUsageState = { rows: AppUsageRow[] | null; failed: boolean; dockerDown: boolean };

/**
 * Reads every app's usage again and again while mounted. Each reading takes Docker about a
 * second, so the next one starts a short pause after the last answer, never on a fixed beat.
 * Speeds need two readings: the first rows have `rate: null`.
 */
export function useAppsUsage(): AppsUsageState {
  const [state, setState] = useState<AppsUsageState>({ rows: null, failed: false, dockerDown: false });

  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let before = new Map<string, Totals | null>();
    let beforeAt = 0;
    const load = async () => {
      try {
        const entries = await appsApi.usage();
        const now = performance.now();
        const seconds = (now - beforeAt) / 1000;
        const rows = entries.map(({ id, usage }) => ({ id, usage, rate: rateOf(before.get(id), usage.network, seconds) }));
        before = new Map(entries.map(({ id, usage }) => [id, usage.network]));
        beforeAt = now;
        if (live) setState({ rows, failed: false, dockerDown: false });
      } catch (error) {
        const dockerDown = error instanceof ApiError && error.code === "unavailable";
        if (live) setState((s) => ({ rows: dockerDown ? null : s.rows, failed: true, dockerDown }));
      }
      if (live) timer = setTimeout(load, PAUSE_MS);
    };
    void load();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, []);

  return state;
}
