import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";

/** Host name and uptime, fetched once and then every minute. */
export function useSummary(): SystemSummaryDto | null {
  const [summary, setSummary] = useState<SystemSummaryDto | null>(null);
  useEffect(() => {
    let live = true;
    const load = () => api.summary().then((s) => live && setSummary(s), () => {});
    load();
    const timer = setInterval(load, 60_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);
  return summary;
}
