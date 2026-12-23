// This server's own names and addresses, shared by the link shortcuts.

import { useEffect, useSyncExternalStore } from "react";
import { api } from "@/api/client";
import { appOpenUrl, type OpenableApp } from "./appOpenUrl";
import { type ServerAddresses, resolveServerUrl } from "./resolveServerUrl";

export type ServerAddressesSnapshot = { readonly server: ServerAddresses | null };

let snapshot: ServerAddressesSnapshot = { server: null };
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();

function publish(next: ServerAddressesSnapshot): void {
  snapshot = next;
  for (const listener of listeners) listener();
}

/** Reads the addresses once per shell. A failed read may be retried. */
export function loadServerAddresses(): Promise<void> {
  if (loading) return loading;
  const request = api.addresses().then(
    (server) => publish({ server }),
    () => {
      loading = null;
    },
  );
  loading = request;
  return request;
}

/** Forgets everything; for tests. */
export function resetServerAddresses(): void {
  loading = null;
  publish({ server: null });
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function current(): ServerAddressesSnapshot {
  return snapshot;
}

/** The addresses, loading them on first use; components re-render once they arrive. */
export function useServerAddresses(): ServerAddressesSnapshot {
  useEffect(() => void loadServerAddresses(), []);
  return useSyncExternalStore(subscribe, current);
}

/** A saved address, opened through the host this page uses when it points at this server. */
export function serverUrl(url: string): string {
  return resolveServerUrl(url, snapshot.server, location);
}

/** The address that opens an installed app from this page, or `null` without a web page. */
export function appAddress(app: OpenableApp): string | null {
  return appOpenUrl(app, location);
}

/** The names needed to recognise a saved server shortcut. */
export function serverAddresses(): ServerAddresses | null {
  return snapshot.server;
}
