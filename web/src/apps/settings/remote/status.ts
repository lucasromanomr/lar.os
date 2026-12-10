// Pure rules of the remote access page: which badge and which button each server state gets,
// and the checks a form runs before it calls the server.

import type { CertificateDto } from "@/api/generated/CertificateDto";
import type { ConnectorStateDto } from "@/api/generated/ConnectorStateDto";
import type { ExposureModeDto } from "@/api/generated/ExposureModeDto";
import type { TailscaleStateDto } from "@/api/generated/TailscaleStateDto";
import type { BadgeTone } from "@/design";
import type { MessageKey } from "@/i18n";

export type StatusView = { tone: BadgeTone; label: MessageKey };

/** What Tailscale's button does in each state; `null` hides it. */
export type TailscaleAction = "install" | "startService" | "connect" | "disconnect" | null;

export function tailscaleView(state: TailscaleStateDto): StatusView & { action: TailscaleAction } {
  switch (state) {
    case "notInstalled": return { tone: "neutral", label: "settings.remote.tailscale.notInstalled", action: "install" };
    case "serviceDown": return { tone: "warning", label: "settings.remote.tailscale.serviceDown", action: "startService" };
    case "missingTun": return { tone: "danger", label: "settings.remote.tailscale.missingTun", action: null };
    case "needsLogin": return { tone: "warning", label: "settings.remote.tailscale.needsLogin", action: "connect" };
    case "starting": return { tone: "accent", label: "settings.remote.tailscale.starting", action: null };
    case "running": return { tone: "success", label: "settings.remote.tailscale.running", action: "disconnect" };
    case "stopped": return { tone: "neutral", label: "settings.remote.tailscale.stopped", action: "connect" };
  }
}

export function connectorView(state: ConnectorStateDto): StatusView {
  switch (state) {
    case "absent": return { tone: "neutral", label: "settings.remote.tunnel.absent" };
    case "running": return { tone: "success", label: "settings.remote.tunnel.running" };
    case "restarting": return { tone: "danger", label: "settings.remote.tunnel.restarting" };
    case "stopped": return { tone: "warning", label: "settings.remote.tunnel.stopped" };
    case "dockerUnavailable": return { tone: "danger", label: "settings.remote.tunnel.dockerUnavailable" };
  }
}

export function certificateView(certificate: CertificateDto | undefined): StatusView {
  if (!certificate) return { tone: "neutral", label: "settings.remote.cert.none" };
  switch (certificate.status) {
    case "active": return { tone: "success", label: "settings.remote.cert.active" };
    case "pending": return { tone: "accent", label: "settings.remote.cert.pending" };
    case "failed": return { tone: "danger", label: "settings.remote.cert.failed" };
  }
}

/** Whole days until `notAfter` (RFC 3339), rounded down; negative once expired. */
export function daysLeft(notAfter: string, now: Date = new Date()): number {
  return Math.floor((Date.parse(notAfter) - now.getTime()) / 86_400_000);
}

const LABEL = /^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/;

/** A public DNS name with at least two labels (`home.example.com`), lower-cased and trimmed. */
export function normalizeHostname(raw: string): string | null {
  const name = raw.trim().toLowerCase().replace(/\.$/, "");
  const labels = name.split(".");
  if (name.length > 253 || labels.length < 2 || !labels.every((l) => LABEL.test(l))) return null;
  return name;
}

/** The ports Tailscale may serve an app on (port 443 stays LarOS's own). */
export function exposurePortError(mode: ExposureModeDto, port: number): MessageKey | null {
  if (!Number.isInteger(port)) return "settings.remote.expose.portInvalid";
  if (mode === "funnel") return port === 8443 || port === 10000 ? null : "settings.remote.expose.funnelPorts";
  if (port === 443) return "settings.remote.expose.port443";
  return port >= 1024 && port <= 65535 ? null : "settings.remote.expose.portRange";
}

/** Tailscale's admin page where an owner or admin generates an auth key. */
export const TAILSCALE_KEYS_URL = "https://login.tailscale.com/admin/settings/keys";

/** An auth key is optional; when given it must look like one (`tskey-…`, no spaces). */
export function authKeyError(raw: string): MessageKey | null {
  const key = raw.trim();
  if (!key) return null;
  return /^tskey-[A-Za-z0-9-]+$/.test(key) ? null : "settings.remote.tailscale.authKeyInvalid";
}
