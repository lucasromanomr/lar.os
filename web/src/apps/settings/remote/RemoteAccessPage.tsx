import { useCallback } from "react";
import { cloudflareApi, routesApi, tailscaleApi } from "@/api/remoteAccess";
import { wireguardApi } from "@/api/wireguard";
import pageStyles from "../Settings.module.css";
import { useResource } from "../useResource";
import { DdnsGroup } from "./ddns/DdnsGroup";
import { DomainGroup } from "./DomainGroup";
import { ExposuresGroup } from "./ExposuresGroup";
import { LocalHttpsGroup } from "./LocalHttpsGroup";
import { PublicationsGroup } from "./PublicationsGroup";
import { TailscaleGroup } from "./TailscaleGroup";
import { TunnelGroup } from "./TunnelGroup";
import { WireguardGroup } from "./wireguard/WireguardGroup";

/**
 * Remote access and HTTPS: the home network certificate, the own domain, dynamic DNS, Tailscale with the apps
 * it serves, the Cloudflare tunnel with its public names, and LarOS's own WireGuard VPN. Each group loads its own data, so
 * one feature failing (Docker down, no Tailscale) never hides the others.
 */
export function RemoteAccessPage() {
  // Tailscale moves on its own (install, sign-in in another tab): poll it.
  const tailscale = useResource(useCallback(() => tailscaleApi.status(), []), 5_000);
  const tunnel = useResource(useCallback(() => cloudflareApi.tunnel(), []), 15_000);
  // Traffic and "connected now" change while the page is open.
  const wireguard = useResource(useCallback(() => wireguardApi.status(), []), 10_000);
  const routes = useResource(useCallback(() => routesApi.list(), []));
  const appRoutes = (routes.data ?? []).filter((r) => r.enabled);

  return (
    <div className={pageStyles.page}>
      <LocalHttpsGroup />
      <DomainGroup />
      <DdnsGroup />
      <TailscaleGroup status={tailscale} />
      {tailscale.data?.state === "running" && tailscale.data.dnsName && (
        <ExposuresGroup dnsName={tailscale.data.dnsName} routes={appRoutes} />
      )}
      <TunnelGroup tunnel={tunnel} />
      {tunnel.data?.configured && (
        <PublicationsGroup routes={appRoutes} apiTokenConfigured={tunnel.data.apiTokenConfigured} />
      )}
      <WireguardGroup status={wireguard} />
    </div>
  );
}
