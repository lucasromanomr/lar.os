import { useEffect, useRef } from "react";
import { useAppEvents } from "./useAppEvents";

/** Calls `reload` whenever installed apps may have changed (a job ended, a container moved). */
export function useReloadOnAppChanges(reload: () => void): void {
  const { appsVersion } = useAppEvents();
  const seen = useRef(appsVersion);
  useEffect(() => {
    if (seen.current === appsVersion) return;
    seen.current = appsVersion;
    reload();
  }, [appsVersion, reload]);
}
