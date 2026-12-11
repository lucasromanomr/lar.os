// Mock of the Pi's journal for the Settings log viewer.
import type { JournalEntryDto } from "../generated/JournalEntryDto";
import { json, type MockRoute } from "./respond";

function event(priority: JournalEntryDto["priority"], identifier: string, message: string, target: string | null = null,
  fields: Record<string, string> = {}): Omit<JournalEntryDto, "at"> {
  return { priority, identifier, message, target, fields: Object.entries(fields).map(([key, value]) => ({ key, value })) };
}

const catalog = event("info", "lar", "app catalog refreshed", "lar::store_wiring", { changed: "false", apps: "266" });
const lar = [
  event("info", "systemd", "Stopping lar.service - LarOS."),
  event("warning", "systemd", "lar.service: State 'stop-sigterm' timed out. Killing."),
  event("info", "systemd", "lar.service: Killing process 893 (lar) with signal SIGKILL."),
  event("info", "systemd", "Started lar.service - LarOS."),
  event("warning", "lar", "FFmpeg hardware decoder not available", "lar_infrastructure::media::ffmpeg", { device: "/dev/video11", fallback: "software" }),
  event("info", "lar", "power meter chosen", "lar_infrastructure::power::meter_probe", { source: "piPmic" }),
  catalog, catalog, catalog,
  event("warning", "lar", "update check failed", "lar_application::updates::check_for_updates", { error: "github failed: GitHub answered 403 Forbidden" }),
  event("error", "lar", "response failed", "tower_http::trace::on_failure", { classification: "Status code: 503 Service Unavailable", latency: "64 ms" }),
  event("debug", "lar", "checking for update releases", "lar::updates_wiring"),
];

const kernel = [
  event("info", "kernel", "Booting Linux on physical CPU 0x0000000000 [0x414fd0b1]"),
  event("info", "kernel", "usb 2-1: new SuperSpeed USB device number 2 using xhci-hcd"),
  event("warning", "kernel", "EXT4-fs (sda1): mounted filesystem with ordered data mode"),
  event("error", "kernel", "brcmfmac: brcmf_set_channel: set chanspec 0x100e fail, reason -52"),
];

const SOURCES: Record<string, readonly Omit<JournalEntryDto, "at">[]> = {
  lar,
  kernel,
  system: [...kernel, ...lar, event("debug", "NetworkManager", "dhcp4 (eth0): state changed new lease")],
};

export const journalMock: MockRoute = (method, url) => {
  if (method !== "GET" || url.pathname !== "/api/v1/system/logs") return undefined;
  const lines = SOURCES[url.searchParams.get("source") ?? "lar"] ?? [];
  const start = Date.now() - lines.length * 60_000;
  return json(200, lines.map((line, index) => ({ ...line, at: new Date(start + index * 60_000 - (index < 4 ? 86_400_000 : 0)).toISOString() })));
};
