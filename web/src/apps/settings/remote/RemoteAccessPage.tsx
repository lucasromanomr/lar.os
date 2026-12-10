import { useCallback } from "react";
import { cloudflareApi, routesApi, tailscaleApi } from "@/api/remoteAccess";
import pageStyles from "../Settings.module.css";
import { useResource } from "../useResource";
import { DomainGroup } from "./DomainGroup";
import { ExposuresGroup } from "./ExposuresGroup";
import { LocalHttpsGroup } from "./LocalHttpsGroup";
import { PublicationsGroup } from "./PublicationsGroup";
import { TailscaleGroup } from "./TailscaleGroup";
import { TunnelGroup } from "./TunnelGroup";

/**
 * Remote access and HTTPS: the home network certificate, the own domain, Tailscale with the apps
 * it serves, and the Cloudflare tunnel with its public names. Each group loads its own data, so
 * one feature failing (Docker down, no Tailscale) never hides the others.
 */
export function RemoteAccessPage() {
  // Tailscale moves on its own (install, sign-in in another tab): poll it.
  const tailscale = useResource(useCallback(() => tailscaleApi.status(), []), 5_000);
  const tunnel = useResource(useCallback(() => cloudflareApi.tunnel(), []), 15_000);
  const routes = useResource(useCallback(() => routesApi.list(), []));
  const appRoutes = (routes.data ?? []).filter((r) => r.enabled);

  return (
    <div className={pageStyles.page}>
      <LocalHttpsGroup />
      <DomainGroup />
      <TailscaleGroup status={tailscale} />
      {tailscale.data?.state === "running" && tailscale.data.dnsName && (
        <ExposuresGroup dnsName={tailscale.data.dnsName} routes={appRoutes} />
      )}
      <TunnelGroup tunnel={tunnel} />
      {tunnel.data?.configured && (
        <PublicationsGroup routes={appRoutes} apiTokenConfigured={tunnel.data.apiTokenConfigured} />
      )}
    </div>
  );
}
