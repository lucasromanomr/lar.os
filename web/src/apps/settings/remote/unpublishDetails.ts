import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import type { MessageKey } from "@/i18n";

/** Pairs the available action with the effects LarOS can tell the user about. */
export function unpublishDetails(publication: PublicationDto, tunnel: TunnelDto | null): {
  canRemove: boolean;
  copy: MessageKey[];
} {
  if (!tunnel) return { canRemove: false, copy: ["settings.remote.unpublishStatusUnknown"] };
  if (tunnel.reconnectNeeded) return { canRemove: false, copy: ["settings.remote.unpublishReconnect"] };
  const copy: MessageKey[] = [
    publication.createdRoute ? "settings.remote.unpublishOwnedRoute" : "settings.remote.unpublishLocal",
  ];
  if (tunnel.credential === "none") {
    copy.push("settings.remote.unpublishNoCredential");
  } else {
    copy.push(tunnel.configured ? "settings.remote.unpublishRule" : "settings.remote.unpublishNoTunnel");
    copy.push(publication.createdDnsRecord
      ? "settings.remote.unpublishOwnedDns" : "settings.remote.unpublishReusedDns");
  }
  return { canRemove: true, copy };
}
