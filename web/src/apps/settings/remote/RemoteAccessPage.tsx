import { useCallback, useContext, useEffect, useRef, useState } from "react";
import { cloudflareApi, routesApi, tailscaleApi } from "@/api/remoteAccess";
import { wireguardApi } from "@/api/wireguard";
import pageStyles from "../Settings.module.css";
import { useResource } from "../useResource";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { notifyAppsChanged } from "@/lib/appJobs/appEvents";
import { AppAddressesGroup } from "./appAddresses/AppAddressesGroup";
import { readAddressState, useAppAddresses } from "./appAddresses/addressResource";
import { SetupAppAddresses } from "./appAddresses/SetupAppAddresses";
import { CloudflareReturnContext } from "./cloudflare/connectionResult";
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
  const cloudflareReady = tunnel.data ? tunnel.data.apiTokenConfigured && !tunnel.data.reconnectNeeded : undefined;
  const ready = connected && Boolean(cloudflareReady);
  const addresses = useAppAddresses(connected);
  const setAddresses = addresses.set;
  const setTunnel = tunnel.set;
  const [setup, setSetup] = useState(false);
  const [publicationsVersion, setPublicationsVersion] = useState(0);

  const offerSetup = useCallback(async (credentials: TunnelDto) => {
    if (!credentials.configured || !credentials.apiTokenConfigured || credentials.reconnectNeeded) return;
    const current = await readAddressState();
    setAddresses(current);
    if (!current.value?.enabled) setSetup(true);
  }, [setAddresses]);
  const saved = useCallback((next: TunnelDto) => {
    setTunnel(next);
    void offerSetup(next);
  }, [offerSetup, setTunnel]);
  const { result, dismiss } = useContext(CloudflareReturnContext);
  const offered = useRef<TunnelDto | null>(null);
  useEffect(() => {
    if (result?.kind !== "connected" || offered.current === result.tunnel) return;
    offered.current = result.tunnel;
    saved(result.tunnel);
    dismiss();
  }, [result, saved, dismiss]);
  // Replacing a working key must not reopen the address setup.
  const tokenSaved = () => void cloudflareApi.tunnel().then(cloudflareReady ? setTunnel : saved, () => void tunnel.reload());

  const changed = () => {
    void addresses.reload();
    notifyAppsChanged();
  };

  const publicationsChanged = () => {
    routes.set(null);
    void routes.reload();
    changed();
  };

  return (
    <div className={pageStyles.page}>
      <TunnelGroup tunnel={tunnel} onSaved={saved} onKeySaved={tokenSaved} />
      {connected && <AppAddressesGroup state={addresses} ready={ready} onSetup={() => setSetup(true)} onChanged={changed} />}
      <PublicationsGroup key={publicationsVersion} routes={routes.failed ? null : routes.data}
        tunnel={tunnel.failed ? null : tunnel.data} onChanged={publicationsChanged} />
      <LocalHttpsGroup />
      <DomainGroup cloudflareReady={cloudflareReady} />
      <DdnsGroup />
      <TailscaleGroup status={tailscale} />
      {tailscale.data?.state === "running" && tailscale.data.dnsName && (
        <ExposuresGroup dnsName={tailscale.data.dnsName} routes={appRoutes} />
      )}
      {setup && ready && !addresses.data?.value?.enabled && <SetupAppAddresses credential={tunnel.data?.credential}
        onNotNow={() => setSetup(false)}
        onDone={() => { setSetup(false); setPublicationsVersion((version) => version + 1); changed(); }} />}
      <WireguardGroup status={wireguard} />
    </div>
  );
}
