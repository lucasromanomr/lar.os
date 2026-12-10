// Fake `/api/v1/network` for `VITE_MOCK=1`, with the real confirm-or-rollback behaviour.
// `?nonetwork` answers 503 (no NetworkManager); `?networkFlaky` makes every confirmation fail
// like a lost connection, so the countdown runs out and the change rolls back.

import type { ChangeKindDto } from "./generated/ChangeKindDto";
import type { NetworkStatusDto } from "./generated/NetworkStatusDto";
import { type MockNetwork, initialNetwork } from "./mockNetworkData";
import { apiError, empty, json } from "./mockResponse";

const WINDOW_SECONDS = 60;
let net = initialNetwork();
let pending: { token: string; kind: ChangeKindDto; deadline: number; before: MockNetwork } | null = null;

const flag = (name: string) => new URLSearchParams(globalThis.location?.search ?? "").has(name);

function expire(): void {
  if (pending && Date.now() >= pending.deadline) {
    net = pending.before;
    pending = null;
  }
}

function routed() {
  return net.interfaces.filter((i) => i.state === "connected" && i.gateway !== null);
}

function wifiOnlyRoute(): boolean {
  const r = routed();
  return r.length === 1 && r[0]?.kind === "wifi";
}

function markPrimary(): void {
  const chosen = net.interfaces.find((i) => i.name === net.primary && i.state === "connected")?.name ?? routed()[0]?.name;
  for (const i of net.interfaces) i.isPrimary = i.name === chosen;
}

function setWifiLink(ssid: string | null, state: "connected" | "disconnected" | "unavailable"): void {
  const wlan = net.interfaces.find((i) => i.kind === "wifi");
  if (wlan) Object.assign(wlan, ssid ? { state, connection: ssid, ipv4: ["192.168.8.182/24"], gateway: "192.168.8.1" } : { state, connection: null, ipv4: [], gateway: null });
  for (const n of net.networks) n.inUse = n.ssid === ssid;
  if (ssid) for (const n of net.networks) if (n.ssid === ssid) n.known = true;
  markPrimary();
}

function status(): NetworkStatusDto {
  const left = pending ? Math.ceil((pending.deadline - Date.now()) / 1000) : 0;
  return { ...structuredClone(net), pending: pending ? { kind: pending.kind, expiresInSeconds: left } : null };
}

type Change = { token: string; expiresInSeconds: number };

/**
 * Applies `apply` under a restore point; it answers an error response to refuse the change.
 * `shape` wraps the reply (forget answers `{ pending }`).
 */
function change(kind: ChangeKindDto, apply: () => Response | void, shape: (c: Change) => unknown = (c) => c): Response {
  if (pending) return apiError(409, "conflict", "another network change is waiting for confirmation");
  const before = structuredClone(net);
  const refused = apply();
  if (refused) {
    net = before;
    return refused;
  }
  const token = Array.from(crypto.getRandomValues(new Uint8Array(32)), (b) => b.toString(16).padStart(2, "0")).join("");
  pending = { token, kind, deadline: Date.now() + WINDOW_SECONDS * 1000, before };
  return json(200, shape({ token, expiresInSeconds: WINDOW_SECONDS }));
}

const refuseOnlyRoute = () =>
  wifiOnlyRoute() ? apiError(409, "network_wifi_only_uplink", "Wi-Fi is the only connection") : undefined;

/** A saved network not in use is deleted at once, like the server does. */
function forget(ssid: string): Response {
  const known = net.networks.find((n) => n.ssid === ssid && n.known);
  if (!known) return apiError(404, "not_found", "no saved network with that name");
  if (!known.inUse) {
    if (pending) return apiError(409, "conflict", "another network change is waiting for confirmation");
    known.known = false;
    return json(200, { pending: null });
  }
  const apply = () => {
    const refused = refuseOnlyRoute();
    if (refused) return refused;
    setWifiLink(null, "disconnected");
    known.known = false;
  };
  return change("forgetWifi", apply, (c) => ({ pending: c }));
}

function mutate(method: string, path: string, body: Record<string, unknown>): Response | null {
  if (method === "POST" && path === "wifi/connect") {
    return change("connectWifi", () => {
      if (body.password === "wrongpass") return apiError(400, "invalid", "could not join the network");
      setWifiLink(String(body.ssid), "connected");
    });
  }
  if (method === "POST" && path === "wifi/disconnect") return change("disconnectWifi", () => refuseOnlyRoute() ?? setWifiLink(null, "disconnected"));
  if (method === "DELETE" && path.startsWith("wifi/networks/")) return forget(decodeURIComponent(path.slice("wifi/networks/".length)));
  if (method === "PUT" && path === "wifi/enabled") {
    const enabled = body.enabled === true;
    return change(enabled ? "wifiOn" : "wifiOff", () => {
      const refused = enabled ? undefined : refuseOnlyRoute();
      if (refused) return refused;
      net.wifiEnabled = enabled;
      setWifiLink(null, enabled ? "disconnected" : "unavailable");
    });
  }
  if (method === "PUT" && path === "primary") {
    const iface = typeof body.interface === "string" ? body.interface : null;
    return change("setPrimary", () => {
      if (iface && !routed().some((i) => i.name === iface)) return apiError(400, "invalid", "not a connected interface with a gateway");
      net.primary = iface;
      markPrimary();
    });
  }
  return null;
}

/** Answers a `/api/v1/network/...` request, or `null` for any other path. */
export function networkMock(method: string, pathname: string, body: unknown): Response | null {
  if (!pathname.startsWith("/api/v1/network/")) return null;
  if (flag("nonetwork")) return apiError(503, "unavailable", "NetworkManager is not running");
  expire();
  const path = pathname.slice("/api/v1/network/".length);
  if (path === "status") return json(200, status());
  if (path === "wifi/networks" && method === "GET") return json(200, net.wifiEnabled ? net.networks : []);
  if (path === "wifi/scan") return empty(202);
  if (path === "confirm") {
    if (flag("networkFlaky")) throw new TypeError("Failed to fetch");
    const token = (body as { token?: unknown } | undefined)?.token;
    if (!pending || pending.token !== token) return apiError(404, "not_found", "nothing to confirm");
    pending = null;
    return empty(204);
  }
  return mutate(method, path, (body ?? {}) as Record<string, unknown>) ?? apiError(404, "not_found", "not found");
}
