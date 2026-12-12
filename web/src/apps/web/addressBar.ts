import { useSyncExternalStore } from "react";
import { currentUsername } from "@/auth/currentUser";

// A shortcut and an app can point to the same page. Keep their choices separate
// without storing the address, which can include private paths or tokens.
const fallback = new Map<string, boolean>();
const listeners = new Set<() => void>();

function key(id: string) {
  return `lar.addressBar.${encodeURIComponent(currentUsername() ?? "")}.${id}`;
}

export function addressBarVisible(id: string): boolean {
  const name = key(id);
  try {
    return fallback.get(name) ?? (localStorage.getItem(name) !== "hidden");
  } catch {
    return true;
  }
}

export function setAddressBar(id: string, visible: boolean) {
  const name = key(id);
  try {
    if (visible) localStorage.removeItem(name);
    else localStorage.setItem(name, "hidden");
    fallback.delete(name);
  } catch {
    fallback.set(name, visible);
  }
  for (const notify of listeners) notify();
}

export function resetAddressBars() {
  fallback.clear();
}

function subscribe(notify: () => void) {
  listeners.add(notify);
  window.addEventListener("storage", notify);
  return () => {
    listeners.delete(notify);
    window.removeEventListener("storage", notify);
  };
}

export function useAddressBar(id: string) {
  return useSyncExternalStore(subscribe, () => addressBarVisible(id));
}
