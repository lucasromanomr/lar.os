// Mock of `GET /api/v1/system/logs`: a few minutes of a Pi's journal.
import type { JournalEntryDto } from "../generated/JournalEntryDto";
import { json, type MockRoute } from "./respond";

const LINES: Record<string, [JournalEntryDto["priority"], string, string][]> = {
  lar: [
    ["info", "lar", "listening on 0.0.0.0:80"],
    ["info", "lar", "store catalog refreshed: 212 apps"],
    ["warning", "lar", "cloudflare connector not restored: no token saved"],
    ["info", "lar", "app pi-hole started"],
    ["error", "lar", "docker events stream ended, reconnecting"],
  ],
  kernel: [
    ["info", "kernel", "Booting Linux on physical CPU 0x0000000000 [0x414fd0b1]"],
    ["info", "kernel", "usb 2-1: new SuperSpeed USB device number 2 using xhci-hcd"],
    ["warning", "kernel", "EXT4-fs (sda1): mounted filesystem with ordered data mode"],
    ["error", "kernel", "brcmfmac: brcmf_set_channel: set chanspec 0x100e fail, reason -52"],
  ],
  system: [
    ["info", "systemd", "Started lar.service - LarOS."],
    ["notice", "sshd", "Accepted publickey for lucas from 192.168.8.10 port 52144"],
    ["info", "smbd", "smbd version 4.19.4 started."],
    ["debug", "NetworkManager", "dhcp4 (eth0): state changed new lease"],
  ],
};

export const journalMock: MockRoute = (method, url) => {
  if (method !== "GET" || url.pathname !== "/api/v1/system/logs") return undefined;
  const lines = LINES[url.searchParams.get("source") ?? "lar"] ?? [];
  const start = Date.now() - lines.length * 60_000;
  return json(200, lines.map(([priority, identifier, message], i) => ({ at: new Date(start + i * 60_000).toISOString(), priority, identifier, message })));
};
