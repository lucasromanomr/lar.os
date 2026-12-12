import { useEffect, useRef } from "react";

/** Read the settings or Compose file once a job has applied the change or rolled it back. */
export function useReloadAfterJob(refresh: string, busy: boolean, reload: () => void) {
  const last = useRef(refresh);
  useEffect(() => {
    if (busy || last.current === refresh) return;
    last.current = refresh;
    reload();
  }, [busy, refresh, reload]);
}
