// LarOS's own WireGuard VPN (`/api/v1/wireguard`).
import { request } from "./client";
import type { WireguardClientConfigDto } from "./generated/WireguardClientConfigDto";
import type { WireguardClientDto } from "./generated/WireguardClientDto";
import type { WireguardSettingsRequest } from "./generated/WireguardSettingsRequest";
import type { WireguardStatusDto } from "./generated/WireguardStatusDto";

const base = "/v1/wireguard";

/** Typed calls of the WireGuard feature. */
export const wireguardApi = {
  status: () => request<WireguardStatusDto>("GET", base),
  /** Installs `wireguard-tools`; resolves when done. */
  install: () => request<void>("POST", `${base}/install`),
  /** Sends the whole form; answers the new state. */
  configure: (settings: WireguardSettingsRequest) => request<WireguardStatusDto>("PUT", base, settings),
  addClient: (name: string) => request<WireguardClientDto>("POST", `${base}/clients`, { name }),
  setClient: (id: number, enabled: boolean) => request<void>("PATCH", `${base}/clients/${id}`, { enabled }),
  removeClient: (id: number) => request<void>("DELETE", `${base}/clients/${id}`),
  /** The device's `.conf` (with its private key): drawn as a QR code or saved as a file. */
  config: (id: number) => request<WireguardClientConfigDto>("GET", `${base}/clients/${id}/config`),
};
