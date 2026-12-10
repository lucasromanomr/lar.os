import { useEffect, useSyncExternalStore } from "react";
import type { SettingsDto } from "@/api/generated/SettingsDto";
import { getServerSettings, loadServerSettings, subscribeServerSettings } from "./serverSettings";

/** Server-wide settings (loaded on first use, shared by every caller); `null` while loading. */
export function useServerSettings(): SettingsDto | null {
  useEffect(() => {
    loadServerSettings().catch(() => {
      // Offline or signed out: the cached appearance stays and the pages show "…".
    });
  }, []);
  return useSyncExternalStore(subscribeServerSettings, getServerSettings, getServerSettings);
}
