// Network and Wi-Fi endpoints (`/api/v1/network`). Every change answers with a token that must
// be confirmed within `expiresInSeconds`, or NetworkManager rolls it back. Forgetting a network
// that is not in use is the exception: it is deleted at once and answers `pending: null`.

import { request } from "./client";
import type { ChangeDto } from "./generated/ChangeDto";
import type { ForgetDto } from "./generated/ForgetDto";
import type { NetworkStatusDto } from "./generated/NetworkStatusDto";
import type { WifiNetworkDto } from "./generated/WifiNetworkDto";

export const networkApi = {
  status: () => request<NetworkStatusDto>("GET", "/v1/network/status"),
  networks: () => request<WifiNetworkDto[]>("GET", "/v1/network/wifi/networks"),
  scan: () => request<void>("POST", "/v1/network/wifi/scan"),
  connect: (ssid: string, password?: string, hidden?: boolean) =>
    request<ChangeDto>("POST", "/v1/network/wifi/connect", { ssid, password, hidden }),
  disconnect: () => request<ChangeDto>("POST", "/v1/network/wifi/disconnect"),
  forget: (ssid: string) => request<ForgetDto>("DELETE", `/v1/network/wifi/networks/${encodeURIComponent(ssid)}`),
  setWifiEnabled: (enabled: boolean) => request<ChangeDto>("PUT", "/v1/network/wifi/enabled", { enabled }),
  /** `null` goes back to automatic (the profiles' own metrics). */
  setPrimary: (iface: string | null) => request<ChangeDto>("PUT", "/v1/network/primary", { interface: iface }),
  confirm: (token: string, signal?: AbortSignal) => request<void>("POST", "/v1/network/confirm", { token }, signal),
};
