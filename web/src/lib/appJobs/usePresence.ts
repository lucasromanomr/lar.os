import { useSyncExternalStore } from "react";
import { snapshot, subscribe, type PresenceState } from "./presenceStore";

/**
 * Every app icon the desktop shows: installed apps with their presence, then `ghost` entries
 * for apps being installed. Loads `GET /api/v1/apps/presence`, then follows `presence` events.
 * Draw ghosts dimmed (`GHOST_OPACITY`) with a progress bar, and badge each icon with `presenceBadge`.
 */
export function usePresence(): PresenceState {
  return useSyncExternalStore(subscribe, snapshot);
}
