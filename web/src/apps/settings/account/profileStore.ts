// The signed-in user's profile, shared by the Settings sidebar card and the Account page, so a
// new name or photo shows in both at once. Loaded on first use; a failure allows a retry.

import { useEffect, useSyncExternalStore } from "react";
import { accountApi } from "@/api/account";
import type { ProfileDto } from "@/api/generated/ProfileDto";

let current: ProfileDto | null = null;
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();

/** Shows `next` everywhere (the answer of a change call). */
export function publishProfile(next: ProfileDto): void {
  current = next;
  for (const listener of listeners) listener();
}

function load(): Promise<void> {
  loading ??= accountApi.profile().then(publishProfile, () => {
    loading = null;
  });
  return loading;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Test seam: forget the loaded profile. */
export function resetProfileStore(): void {
  current = null;
  loading = null;
}

/** The profile, `null` until it loads. */
export function useProfile(): ProfileDto | null {
  useEffect(() => {
    void load();
  }, []);
  return useSyncExternalStore(subscribe, () => current);
}
