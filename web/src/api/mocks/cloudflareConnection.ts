import type { CloudflareCredentialDto } from "../generated/CloudflareCredentialDto";
import type { ConnectTunnelDto } from "../generated/ConnectTunnelDto";
import type { TunnelDto } from "../generated/TunnelDto";
import { addressScenario as scenario, mockAddressScenario } from "./appAddressScenario";
import { mockChosenName } from "./appAddresses";
import { json, noContent } from "./respond";

const connected = mockAddressScenario || scenario === null || ["connected", "reconnect", "public-names", "public-names-no-credential"].includes(scenario);
const oauth = ["oauth", "connected", "reconnect"].includes(scenario ?? "");
const hasCredential = connected && scenario !== "public-names-no-credential";
const tunnelId = "example-tunnel";

let tunnel: TunnelDto = {
  configured: connected, tunnelId: connected ? tunnelId : null, tunnelName: hasCredential ? "LarOS Home" : null,
  accountName: connected ? "Home account" : null, connector: connected ? "running" : "absent",
  apiTokenConfigured: hasCredential, credential: hasCredential ? (oauth ? "oauth" : "apiKey") : "none",
  reconnectNeeded: scenario === "reconnect", oauthAvailable: oauth, connections: hasCredential ? 4 : null,
  createdByLaros: scenario === "connected" || scenario === "reconnect",
};

/** The mock tunnel status shared by certificates, publications and app addresses. */
export const mockCloudflareTunnel = () => tunnel;

/** Mirrors saving a key from the manual certificate flow. */
export function saveMockCloudflareKey(): void {
  tunnel = { ...tunnel, apiTokenConfigured: true, credential: "apiKey", reconnectNeeded: false };
}

function connect(body: Record<string, unknown>, credential: CloudflareCredentialDto): Response {
  if (scenario === "permission") return json(400, { code: "cloudflare_tunnel_permission" });
  if (scenario === "no-domain") return json(400, { code: "cloudflare_no_active_zone" });
  if (credential === "none") return json(400, { code: "cloudflare_token_missing" });
  tunnel = { ...tunnel, credential, apiTokenConfigured: true, reconnectNeeded: false };
  if (scenario === "accounts" && !body.accountId && !tunnel.configured) {
    return json(200, { kind: "chooseAccount", accounts: [
      { id: "home", name: "Home account" }, { id: "work", name: "Work account" },
    ] } satisfies ConnectTunnelDto);
  }
  if (scenario === "tunnel" && !body.choice && !tunnel.configured) {
    return json(200, { kind: "chooseTunnel", tunnels: [
      { id: "example-existing", name: "Existing tunnel", hostnames: ["home.example.com", "photos.example.com"], connectorRunning: true, managedLocally: false },
      { id: "example-local", name: "Local tunnel", hostnames: ["local.example.com"], connectorRunning: false, managedLocally: true },
    ] } satisfies ConnectTunnelDto);
  }
  if (!tunnel.configured) {
    const choice = body.choice as { kind?: string } | undefined;
    tunnel = {
      ...tunnel, configured: true, tunnelId, tunnelName: choice?.kind === "use" ? "Existing tunnel" : "LarOS Home",
      accountName: body.accountId === "work" ? "Work account" : "Home account", connector: "running",
      connections: 1, createdByLaros: choice?.kind !== "use",
    };
  }
  return json(200, { kind: "connected", tunnel } satisfies ConnectTunnelDto);
}

function oauthRoute(method: string, path: string, body: Record<string, unknown>): Response | undefined {
  if (path === "/api/v1/cloudflare/oauth/start" && method === "POST") {
    if (!tunnel.oauthAvailable) return json(400, { code: "cloudflare_oauth_unavailable" });
    // The demo returns through browser Back and a sample response. It never contacts Cloudflare.
    return json(200, { authorizationUrl: "https://example.com/" });
  }
  if (path === "/api/v1/cloudflare/oauth/finish" && method === "POST") {
    if (body.state !== "example-state") return json(400, { code: "cloudflare_oauth_wrong_state" });
    if (body.error) return json(400, { code: body.error === "access_denied" ? "cloudflare_oauth_denied" : "cloudflare_oauth_refused" });
    return connect({}, "oauth");
  }
  if (path === "/api/v1/cloudflare/oauth" && method === "DELETE") {
    if (tunnel.credential === "oauth") tunnel = { ...tunnel, credential: "none", apiTokenConfigured: false, reconnectNeeded: false };
    return noContent();
  }
}

/** Simulates the connection endpoints without sending credentials to any provider. */
export function mockCloudflareConnection(method: string, url: URL, body: Record<string, unknown>): Response | undefined {
  const path = url.pathname;
  if (path === "/api/v1/cloudflare/connect" && method === "POST") return connect(body, body.apiToken ? "apiKey" : tunnel.credential);
  if (path !== "/api/v1/cloudflare/tunnel") return oauthRoute(method, path, body);
  if (method === "PUT") {
    tunnel = { ...tunnel, configured: true, tunnelId, connector: "running", accountName: null,
      tunnelName: tunnel.apiTokenConfigured ? "LarOS Home" : null, connections: 4, createdByLaros: false };
  }
  if (method === "DELETE") {
    if (url.searchParams.get("deleteOnCloudflare") === "true") {
      if (!tunnel.createdByLaros) return json(409, { code: "cloudflare_tunnel_not_ours" });
      if (mockChosenName()) return json(409, { code: "app_addresses_tunnel_in_use" });
    }
    tunnel = { ...tunnel, configured: false, tunnelId: null, tunnelName: null, accountName: null,
      connector: "absent", connections: null, createdByLaros: false };
    return noContent();
  }
  return json(200, tunnel);
}
