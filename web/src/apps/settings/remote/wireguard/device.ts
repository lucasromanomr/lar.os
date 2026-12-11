import type { WireguardClientDto } from "@/api/generated/WireguardClientDto";
import type { WireguardServerDto } from "@/api/generated/WireguardServerDto";
import type { WireguardStatusDto } from "@/api/generated/WireguardStatusDto";
import type { WireguardSettingsRequest } from "@/api/generated/WireguardSettingsRequest";
import type { MessageKey, Vars } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { relativeTime } from "../../account/sessionText";

/** WireGuard devices renew their session at least every 2 minutes while in use. */
const ONLINE_MS = 3 * 60_000;

/** A translation key with its values. */
export type Text = { key: MessageKey; vars?: Vars };

/** The device sent a handshake recently, so it is connected now. */
export function isOnline(device: WireguardClientDto, now: number): boolean {
  return device.enabled && device.latestHandshake !== null && now - Date.parse(device.latestHandshake) < ONLINE_MS;
}

/** "Connected now · ↓ 12 MB ↑ 3 MB", "Last seen 2 hours ago", "Never connected" or "Off". */
export function deviceState(device: WireguardClientDto, now: number, locale: string): Text {
  if (!device.enabled) return { key: "settings.remote.wireguard.deviceOff" };
  const traffic = { rx: formatBytes(device.rxBytes, locale), tx: formatBytes(device.txBytes, locale) };
  if (isOnline(device, now)) return { key: "settings.remote.wireguard.online", vars: traffic };
  if (device.latestHandshake === null) return { key: "settings.remote.wireguard.never" };
  const when = relativeTime(device.latestHandshake, now, locale) ?? "";
  return { key: "settings.remote.wireguard.lastSeen", vars: { when, ...traffic } };
}

/** The form's starting values: the saved settings, or free suggestions on a first setup. */
export function initialForm(status: WireguardStatusDto): WireguardSettingsRequest {
  const s: WireguardServerDto | null = status.server;
  if (s) return { enabled: s.enabled, endpoint: s.endpoint, port: s.port, subnet: s.subnet, routeAll: s.routeAll, dns: s.dns };
  return { enabled: true, endpoint: "", port: status.suggestedPort, subnet: status.suggestedSubnet, routeAll: false, dns: "1.1.1.1" };
}

/** A port people can type: a whole number from 1024 to 65535, else `null`. */
export function parsePort(text: string): number | null {
  const port = Number(text.trim());
  return Number.isInteger(port) && port >= 1024 && port <= 65535 ? port : null;
}

/** Saves `text` as a file named `fileName` through a temporary link. */
export function saveFile(fileName: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1_000);
}
