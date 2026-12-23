import { useCallback, useState } from "react";
import { cloudflareApi, routesApi, tailscaleApi } from "@/api/remoteAccess";
import { wireguardApi } from "@/api/wireguard";
import pageStyles from "../Settings.module.css";
import { useResource } from "../useResource";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { notifyAppsChanged } from "@/lib/appJobs/appEvents";
import { AppAddressesGroup } from "./appAddresses/AppAddressesGroup";
import { readAddressState } from "./appAddresses/addressResource";
import { SetupAppAddresses } from "./appAddresses/SetupAppAddresses";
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
  const connected = tunnel.data?.configured ?? false;
  const ready = connected && Boolean(tunnel.data?.apiTokenConfigured);
  const addresses = useResource(useCallback(() => connected ? readAddressState() : Promise.resolve(null), [connected]));
  const [setup, setSetup] = useState(false);
  const [publicationsVersion, setPublicationsVersion] = useState(0);

  const offerSetup = async (credentials: TunnelDto) => {
    if (!credentials.configured || !credentials.apiTokenConfigured) return;
    const current = await readAddressState();
    addresses.set(current);
    if (current.value?.enabled === false || current.code === "cloudflare_unreachable" || current.code === "cloudflare_token_permission") {
      setSetup(true);
    }
  };
  const tokenSaved = () => void cloudflareApi.tunnel().then((credentials) => {
    tunnel.set(credentials);
    void offerSetup(credentials);
  }, () => void tunnel.reload());

  const changed = () => {
    void addresses.reload();
    notifyAppsChanged();
  };


  return (
    <div className={pageStyles.page}>
      <LocalHttpsGroup />
      <DomainGroup onTokenSaved={tokenSaved} />
      <DdnsGroup />
      <TailscaleGroup status={tailscale} />
      {tailscale.data?.state === "running" && tailscale.data.dnsName && (
        <ExposuresGroup dnsName={tailscale.data.dnsName} routes={appRoutes} />
      )}
      <TunnelGroup tunnel={tunnel} onSaved={(next) => void offerSetup(next)} />
      {connected && <>
        <PublicationsGroup key={publicationsVersion} routes={appRoutes} apiTokenConfigured={ready} onChanged={changed} />
        <AppAddressesGroup state={addresses} ready={ready} onSetup={() => setSetup(true)} onChanged={changed} />
      </>}
      {setup && ready && !addresses.data?.value?.enabled && <SetupAppAddresses
        onNotNow={() => setSetup(false)}
        onDone={() => { setSetup(false); setPublicationsVersion((version) => version + 1); changed(); }} />}
      <WireguardGroup status={wireguard} />
    </div>
  );
}
