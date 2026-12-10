// This server's names and addresses (and, when the page uses a public name, the gateway's
// publications), read once per session and shared by every link tile and app button.

import { useEffect, useSyncExternalStore } from "react";
import { api } from "@/api/client";
import { cloudflareApi, routesApi } from "@/api/remoteAccess";
import { type GatewayView, appOpenUrl, needsGatewayView, type OpenableApp } from "./appOpenUrl";
import { type ServerAddresses, resolveServerUrl } from "./resolveServerUrl";

export type ServerAddressesSnapshot = { readonly server: ServerAddresses | null; readonly gateway: GatewayView | null };

let snapshot: ServerAddressesSnapshot = { server: null, gateway: null };
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();

function publish(next: ServerAddressesSnapshot): void {
  snapshot = next;
  for (const listener of listeners) listener();
}

/** The gateway's routes and publications; `null` when either cannot be read (the app then opens on its port). */
async function readGateway(): Promise<GatewayView | null> {
  try {
    const [routes, publications] = await Promise.all([routesApi.list(), cloudflareApi.publications()]);
    return { routes, publications };
  } catch {
    return null;
  }
}

/**
 * Reads the addresses once; later calls reuse the first answer and a failure (no session yet)
 * is retried on the next call. The gateway is only read when the page uses a name that is not
 * the server's own, so on the LAN or the tailnet this is a single request.
 */
export function loadServerAddresses(): Promise<void> {
  if (loading) return loading;
  const request = api.addresses().then(
    async (server) => {
      publish({ server, gateway: null });
      if (needsGatewayView(location.hostname, server)) publish({ server, gateway: await readGateway() });
    },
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
  publish({ server: null, gateway: null });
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
  return appOpenUrl(app, location, snapshot.gateway);
}
