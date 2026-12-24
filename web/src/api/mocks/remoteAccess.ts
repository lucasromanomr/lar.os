// Mock of remote access: certificates, Tailscale, Cloudflare Tunnel and gateway routes, kept in
// memory for the visit. Starts with everything set up, so screenshots show a full page.

import type { AcmeOverviewDto } from "../generated/AcmeOverviewDto";
import type { CertificateDto } from "../generated/CertificateDto";
import type { ExposureDto } from "../generated/ExposureDto";
import type { PublicationDto } from "../generated/PublicationDto";
import type { RouteDto } from "../generated/RouteDto";
import type { TailscaleSettingsDto } from "../generated/TailscaleSettingsDto";
import type { TailscaleStatusDto } from "../generated/TailscaleStatusDto";
import { mockAddressInventory } from "../mockApps";
import { addressScenario, guidedAddressSetup, manualAddressList, mockAddressScenario } from "./appAddressScenario";
import { mockAppAddressRoute, mockChosenName, setMockAddressPublications } from "./appAddresses";
import { mockCloudflareConnection, mockCloudflareTunnel, saveMockCloudflareKey } from "./cloudflareConnection";
import { type MockRoute, json, noContent } from "./respond";

const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();

const routes: RouteDto[] = [
  { id: 1, hostname: mockAddressScenario ? "photos.example.com" : "photos.laros.local", target: "http://127.0.0.1:2283", gate: true, appId: mockAddressScenario ? "photo-vault" : "immich", enabled: true },
  { id: 2, hostname: "movies.laros.local", target: "http://127.0.0.1:8096", gate: false, appId: "jellyfin", enabled: true },
];
let certificates: CertificateDto[] = [
  { id: "local", source: "local", names: ["laros.local", "192.168.8.181"], notAfter: inDays(380), status: "active", lastError: null },
  { id: "acme-home.example.com", source: "acme", names: ["home.example.com"], notAfter: inDays(71), status: "active", lastError: null },
];
let acme: AcmeOverviewDto = { domain: "home.example.com", email: null, staging: false, method: "dns01", cloudflareTokenSaved: true };
let tailscale: TailscaleStatusDto = {
  state: "running", authUrl: null, hostname: "laros", dnsName: "laros.tail1234.ts.net", ips: ["100.101.102.103", "fd7a:115c:a1e0::1"],
  tailnet: "tail1234.ts.net", httpsEnabled: true,
  peers: [
    { name: "iphone", dnsName: "iphone.tail1234.ts.net", os: "iOS", online: true, ips: ["100.64.0.2"] },
    { name: "macbook", dnsName: "macbook.tail1234.ts.net", os: "macOS", online: false, ips: ["100.64.0.3"] },
  ],
};
let tailscaleSettings: TailscaleSettingsDto = {
  saved: true, hasKey: true, hostname: "laros", ssh: false, exitNode: false, advertiseLan: true, sshNeedsTailnet: false,
};
let exposures: ExposureDto[] = [{ id: 1, routeId: 1, mode: "tailnet", port: 8443, active: true }];
let publications: PublicationDto[] = [
  { id: 1, hostname: "laros.example.com", url: "https://laros.example.com", routeId: null, createdRoute: false, createdDnsRecord: true },
  { id: 2, hostname: "photos.example.com", url: "https://photos.example.com", routeId: 1, createdRoute: true, createdDnsRecord: true },
];
if (!mockCloudflareTunnel().configured || guidedAddressSetup) publications = [];
else if (manualAddressList) publications = publications.filter((p) => p.routeId === null);
if (addressScenario === "addresses-uninstall") {
  routes.push({ id: 3, hostname: "gallery.example.com", target: "http://127.0.0.1:2283", gate: true, appId: "photo-vault", enabled: true });
  publications.push({ id: 3, hostname: "gallery.example.com", url: "https://gallery.example.com", routeId: 3, createdRoute: false, createdDnsRecord: false });
}
if (addressScenario === "public-names" || addressScenario === "public-names-no-credential") {
  publications.push({ id: 4, hostname: "archive.example.com", url: "https://archive.example.com", routeId: 4, createdRoute: true, createdDnsRecord: true });
}
setMockAddressPublications(publications);
let nextId = 10;

function publishName(hostname: string, routeId: number | null = null): PublicationDto {
  const created = { id: nextId++, hostname, url: `https://${hostname}`, routeId, createdRoute: routeId !== null, createdDnsRecord: true };
  publications = [...publications, created];
  setMockAddressPublications(publications);
  return created;
}

type Body = Record<string, unknown>;

function certificatesRoute(method: string, path: string, body: Body): Response | undefined {
  if (path === "/api/v1/certificates" && method === "GET") return json(200, certificates);
  if (path === "/api/v1/certificates/local") {
    if (method === "DELETE") return (certificates = certificates.filter((c) => c.source !== "local")), noContent();
    const local: CertificateDto = { id: "local", source: "local", names: ["laros.local"], notAfter: inDays(397), status: "active", lastError: null };
    certificates = [local, ...certificates.filter((c) => c.source !== "local")];
    return json(200, local);
  }
  if (path === "/api/v1/certificates/acme") {
    if (method === "PUT") acme = { ...acme, domain: String(body.domain), email: body.email ? String(body.email) : null, staging: Boolean(body.staging), method: body.method === "http01" ? "http01" : "dns01" };
    return json(200, { ...acme, cloudflareTokenSaved: mockCloudflareTunnel().apiTokenConfigured });
  }
  if (path === "/api/v1/certificates/acme/issue") return new Response(null, { status: 202 });
  if (path === "/api/v1/certificates/dns/cloudflare") {
    saveMockCloudflareKey();
    return noContent();
  }
  return undefined;
}

function tailscaleRoute(method: string, path: string, body: Body): Response | undefined {
  if (path === "/api/v1/tailscale/status") return json(200, tailscale);
  if (path === "/api/v1/tailscale/exposures") {
    if (method === "GET") return json(200, exposures);
    const created: ExposureDto = { id: nextId++, routeId: Number(body.routeId), mode: body.mode === "funnel" ? "funnel" : "tailnet", port: Number(body.port), active: true };
    exposures = [...exposures, created];
    return json(201, created);
  }
  const exposure = /^\/api\/v1\/tailscale\/exposures\/(\d+)$/.exec(path);
  if (exposure) return (exposures = exposures.filter((e) => e.id !== Number(exposure[1]))), noContent();
  if (path === "/api/v1/tailscale/settings") return json(200, tailscaleSettings);
  if (path === "/api/v1/tailscale/saved-key") tailscaleSettings = { ...tailscaleSettings, hasKey: false };
  if (path === "/api/v1/tailscale/down") tailscale = { ...tailscale, state: "stopped" };
  if (path === "/api/v1/tailscale/resume") tailscale = { ...tailscale, state: "running" };
  if (path === "/api/v1/tailscale/up") {
    tailscale = { ...tailscale, state: "running" };
    const hasKey = body.authKey ? Boolean(body.rememberKey) : tailscaleSettings.hasKey;
    tailscaleSettings = { ...tailscaleSettings, saved: true, hasKey, ssh: Boolean(body.ssh), advertiseLan: Boolean(body.advertiseLan) };
  }
  if (path.startsWith("/api/v1/tailscale/")) return noContent();
  return undefined;
}

function cloudflareRoute(method: string, path: string, body: Body): Response | undefined {
  if (path === "/api/v1/cloudflare/publications") {
    if (method === "GET") return json(200, publications);
    return json(201, publishName(String(body.hostname), (body.routeId as number | null) ?? null));
  }
  const publication = /^\/api\/v1\/cloudflare\/publications\/(\d+)$/.exec(path);
  if (publication) {
    if (mockCloudflareTunnel().reconnectNeeded) return json(409, { code: "cloudflare_reconnect_needed" });
    const id = Number(publication[1]);
    const item = publications.find((entry) => entry.id === id);
    if (item && item.hostname === mockChosenName()) {
      return json(409, { code: "app_addresses_name_in_use", params: { host: item.hostname } });
    }
    publications = publications.filter((entry) => entry.id !== id);
    setMockAddressPublications(publications);
    return noContent();
  }
  return undefined;
}

/** Answers the remote access page's calls. */
export const remoteAccessMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (path === "/api/v1/gateway/routes" && method === "GET") return json(200, routes);
  const fields = (body ?? {}) as Body;
  const tunnel = mockCloudflareTunnel();
  return mockCloudflareConnection(method, url, fields) ?? mockAppAddressRoute(method, url, fields, { tunnel: tunnel.configured, token: tunnel.apiTokenConfigured && !tunnel.reconnectNeeded, publications, publish: publishName, apps: mockAddressInventory })
    ?? certificatesRoute(method, path, fields) ?? tailscaleRoute(method, path, fields) ?? cloudflareRoute(method, path, fields);
};
