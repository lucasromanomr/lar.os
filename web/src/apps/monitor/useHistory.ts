import { useEffect, useState } from "react";
import type { HistoryDto } from "@/api/generated/HistoryDto";
import { historyApi, type HistoryRange } from "@/api/history";

/** A new point is stored once a minute, so asking more often shows nothing new. */
const REFRESH_MS = 60_000;

/** The stored window `range`, read again every minute; null until it arrives or while it fails. */
export function useHistory(range: HistoryRange): HistoryDto | null {
  const [data, setData] = useState<HistoryDto | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () =>
      historyApi.get(range).then(
        (next) => {
          if (alive) setData(next);
        },
        () => {
          // Keep what is shown; the next minute tries again.
        },
      );
    void load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [range]);
  return data?.range === range ? data : null;
}
