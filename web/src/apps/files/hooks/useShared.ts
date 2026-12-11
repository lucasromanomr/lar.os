import { useEffect, useSyncExternalStore } from "react";
import { sharesApi } from "@/api/shares";
import { shareLinksApi } from "@/api/shareLinks";
import { isAdmin } from "@/auth/currentUser";
import type { ShareDto } from "@/api/generated/ShareDto";
import type { ShareLinkDto } from "@/api/generated/ShareLinkDto";
import { buildMarks, type ShareMark } from "../lib/shareMarks";

type Shared = { shares: readonly ShareDto[]; marks: ReadonlyMap<string, ShareMark> };

// One copy for every Files window of the tab; reloaded after any sharing change.
let shared: Shared | null = null;
let loading = false;
const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Loads network shares and share links again. Either failing (Samba missing, say) counts as none. */
export function refreshShared(): void {
  if (loading) return;
  // Members cannot see shares or links: there is nothing to load for them.
  if (!isAdmin()) {
    shared = { shares: [], marks: new Map() };
    for (const listener of listeners) listener();
    return;
  }
  loading = true;
  const networkShares = sharesApi.overview().then((o) => o.shares, (): ShareDto[] => []);
  const publicLinks = shareLinksApi.list().catch((): ShareLinkDto[] => []);
  Promise.all([networkShares, publicLinks]).then(([shares, links]) => {
    loading = false;
    shared = { shares, marks: buildMarks(shares, links) };
    for (const listener of listeners) listener();
  });
}

function useStore(): Shared | null {
  useEffect(() => {
    if (!shared) refreshShared();
  }, []);
  return useSyncExternalStore(subscribe, () => shared, () => null);
}

/** The folders shared on the network, for the sidebar. */
export function useNetworkShares(): readonly ShareDto[] {
  return useStore()?.shares ?? [];
}

/** How `path` is shared, or null. */
export function useShareMark(path: string): ShareMark | null {
  return useStore()?.marks.get(path) ?? null;
}

/** Lookup for plain functions such as menu builders (does not subscribe). */
export function shareMarkOf(path: string): ShareMark | null {
  return shared?.marks.get(path) ?? null;
}
