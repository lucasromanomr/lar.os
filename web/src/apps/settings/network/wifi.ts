// Pure rules for the Wi-Fi list and the join form, mirroring the server's checks so mistakes
// show up before a change (and its rollback window) starts.

import type { NetworkInterfaceDto } from "@/api/generated/NetworkInterfaceDto";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";

/** Bars to draw for a signal strength: 0 (barely there) to 3 (strong). */
export function signalBars(percent: number): 0 | 1 | 2 | 3 {
  if (percent >= 67) return 3;
  if (percent >= 45) return 2;
  if (percent >= 25) return 1;
  return 0;
}

/** The network in use first, then saved networks, then by signal; ties by name. */
export function sortNetworks(networks: readonly WifiNetworkDto[]): WifiNetworkDto[] {
  const rank = (n: WifiNetworkDto) => (n.inUse ? 0 : n.known ? 1 : 2);
  return [...networks].sort(
    (a, b) => rank(a) - rank(b) || b.signalPercent - a.signalPercent || a.ssid.localeCompare(b.ssid),
  );
}

/** LarOS can join open and WPA personal networks only; names with invalid bytes cannot be picked. */
export function canJoin(network: WifiNetworkDto): boolean {
  return network.security !== "wep" && network.security !== "enterprise" && !network.ssid.includes("�");
}

/** A password is asked for a new secured network; saved networks reuse the stored one. */
export function needsPassword(network: WifiNetworkDto): boolean {
  return !network.known && network.security !== "open";
}

export type PasswordProblem = "length" | "characters" | null;

/** 8 to 63 printable ASCII characters (passphrase) or exactly 64 hex digits (raw key). */
export function wifiPasswordProblem(password: string): PasswordProblem {
  if (/^[0-9a-fA-F]{64}$/.test(password)) return null;
  if (password.length < 8 || password.length > 63) return "length";
  return /^[\x20-\x7E]+$/.test(password) ? null : "characters";
}

/** SSIDs are 1 to 32 bytes of UTF-8. */
export function ssidValid(ssid: string): boolean {
  const bytes = new TextEncoder().encode(ssid).length;
  return bytes >= 1 && bytes <= 32;
}

/** The connected Wi-Fi interface carries the only default route: cutting it is refused. */
export function wifiIsOnlyRoute(interfaces: readonly NetworkInterfaceDto[]): boolean {
  const routed = interfaces.filter((i) => i.state === "connected" && i.gateway !== null);
  return routed.length === 1 && routed[0]?.kind === "wifi";
}
