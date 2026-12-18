import { useEffect } from "react";

/** Optional OS integration. The in-app counter keeps working even if the platform refuses. */
async function paintBadge(unread: number): Promise<void> {
  try {
    if (!navigator.clearAppBadge) return;
    if (unread > 0) await navigator.setAppBadge?.(unread);
    else await navigator.clearAppBadge();
  } catch {
    // Browser policy or the current installation may disallow badges.
  }
}

export function useAppBadge(unread: number) {
  useEffect(() => { void paintBadge(unread); }, [unread]);
  useEffect(() => () => { void paintBadge(0); }, []);
}
