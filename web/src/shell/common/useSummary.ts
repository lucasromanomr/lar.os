import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";

/**
 * Host name and uptime, fetched once and then every minute. A failed fetch clears it, so the
 * status indicators (which read `null` as offline) stop claiming the server is online.
 */
export function useSummary(): SystemSummaryDto | null {
  const [summary, setSummary] = useState<SystemSummaryDto | null>(null);
  useEffect(() => {
    let live = true;
    const load = () => api.summary().then(
        (s) => live && setSummary(s),
        () => live && setSummary(null),
      );
    load();
    const timer = setInterval(load, 60_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);
  return summary;
}
