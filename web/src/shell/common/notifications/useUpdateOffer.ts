import { useEffect, useState } from "react";
import { updatesApi } from "@/api/updates";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";

const REFRESH_MS = 60_000;

/** Read the server's cached offer only while the administrator's shell is visible. */
export function useUpdateOffer() {
  const [status, setStatus] = useState<UpdateStatusDto | null>(null);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let pending: AbortController | undefined;

    function refresh() {
      clearTimeout(timer);
      pending?.abort();
      if (document.hidden) return;
      const request = new AbortController();
      pending = request;
      void updatesApi.status(request.signal).then(
        (answer) => { if (!request.signal.aborted) setStatus(answer); },
        () => { /* A network failure does not withdraw the last known offer. */ },
      ).finally(() => {
        if (!request.signal.aborted) timer = setTimeout(refresh, REFRESH_MS);
      });
    }

    refresh();
    document.addEventListener("visibilitychange", refresh);
    return () => {
      document.removeEventListener("visibilitychange", refresh);
      clearTimeout(timer);
      pending?.abort();
    };
  }, []);

  if (!status?.enabled || !status.updateAvailable || !status.latest) return null;
  if (status.state === "downloading" || status.state === "installing") return null;
  return status.latest.version;
}
