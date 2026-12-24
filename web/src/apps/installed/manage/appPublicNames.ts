import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { RouteDto } from "@/api/generated/RouteDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import type { MessageKey } from "@/i18n";

/** Matches app-owned publications by route ID and reads the separately managed Cloudflare names. */
export function splitRemovalNames(
  appId: string,
  routes: readonly RouteDto[],
  publications: readonly PublicationDto[],
  addresses: AppAddressesDto | null,
) {
  const routeIds = new Set(routes.filter((route) => route.appId === appId).map((route) => route.id));
  return {
    published: publications.filter((name) => name.routeId !== null && routeIds.has(name.routeId)),
    handMade: addresses?.handMadeKnown
      ? addresses.apps.find((app) => app.appId === appId)?.handMadeHostnames ?? []
      : [],
  };
}

/** Describes the available cleanup without assuming a saved credential or claiming a reused DNS record. */
export function removalNameDetail(name: PublicationDto, tunnel: TunnelDto | null): MessageKey | undefined {
  if (!tunnel) return undefined;
  if (tunnel.reconnectNeeded || tunnel.credential === "none") {
    return tunnel.reconnectNeeded || tunnel.configured || name.createdDnsRecord
      ? "installed.removeDialog.cloudflarePending"
      : "installed.removeDialog.cloudflareStays";
  }
  if (!tunnel.configured) return name.createdDnsRecord
    ? "installed.removeDialog.tryDns"
    : "installed.removeDialog.cloudflareStays";
  return name.createdDnsRecord ? "installed.removeDialog.tryRuleAndDns" : "installed.removeDialog.tryRule";
}
