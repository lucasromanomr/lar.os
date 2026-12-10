import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError } from "@/api/client";
import type { NetworkStatusDto } from "@/api/generated/NetworkStatusDto";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { networkApi } from "@/api/network";

export type NetworkData =
  | { kind: "loading" }
  | { kind: "unavailable" }
  | { kind: "error" }
  | { kind: "ready"; status: NetworkStatusDto; networks: WifiNetworkDto[] };

/** How long NetworkManager takes to fill in a new scan before the list is read again. */
const SCAN_SETTLE_MS = 4000;
/** How often the page reads again while a change (maybe from another browser) awaits confirmation. */
const PENDING_POLL_MS = 3000;

/** Status and visible Wi-Fi networks. 503 means there is no NetworkManager on this machine. */
export function useNetwork() {
  const [data, setData] = useState<NetworkData>({ kind: "loading" });
  const [scanning, setScanning] = useState(false);
  const live = useRef(true);

  const refresh = useCallback(async () => {
    try {
      const status = await networkApi.status();
      // No Wi-Fi adapter answers 503 here; the page still shows the wired side.
      const networks = await networkApi.networks().catch(() => []);
      if (live.current) setData({ kind: "ready", status, networks });
    } catch (error) {
      if (!live.current) return;
      setData((prev) => {
        if (error instanceof ApiError && error.status === 503) return { kind: "unavailable" };
        // Keep what is on screen when a refresh fails during a network change.
        return prev.kind === "ready" ? prev : { kind: "error" };
      });
    }
  }, []);

  const scan = useCallback(async () => {
    setScanning(true);
    try {
      await networkApi.scan();
      await new Promise((resolve) => setTimeout(resolve, SCAN_SETTLE_MS));
      await refresh();
    } catch {
      // Scanning is best effort; the current list stays.
    } finally {
      if (live.current) setScanning(false);
    }
  }, [refresh]);

  useEffect(() => {
    live.current = true;
    void refresh();
    return () => {
      live.current = false;
    };
  }, [refresh]);

  // Until a pending change is kept or rolled back, its countdown and the temporary state on screen
  // are only right if read again; nothing else tells this page when another browser's change ends.
  const pending = data.kind === "ready" && data.status.pending !== null;
  useEffect(() => {
    if (!pending) return;
    const timer = setInterval(() => void refresh(), PENDING_POLL_MS);
    return () => clearInterval(timer);
  }, [pending, refresh]);

  return { data, refresh, scan, scanning };
}
