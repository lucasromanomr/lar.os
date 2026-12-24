import type { AppAddressesDto } from "../generated/AppAddressesDto";
import type { AppAddressSetupDto } from "../generated/AppAddressSetupDto";
import type { AppDto } from "../generated/AppDto";
import type { AppsOverviewDto } from "../generated/AppsOverviewDto";
import type { PublicationDto } from "../generated/PublicationDto";
import { addressScenario, guidedAddressSetup, manualAddressList, mockAddressScenario, mockAddressZone } from "./appAddressScenario";
import { mockAddressEdit, mockAddressRows, mockDisableInstalledAddresses, mockInstallAddress } from "./appAddressRows";
import { failure, json, noContent } from "./respond";

const params = new URLSearchParams(globalThis.location?.search);
const NAME = "laros.example.com";
const MANUAL = "home.example.com";
const SERVICE = "http://192.168.8.181:3000";
let mockPublications: readonly PublicationDto[] = [];

/** Keeps the address and app-inventory fixtures in step with publication edits. */
export function setMockAddressPublications(publications: readonly PublicationDto[]): void {
  mockPublications = publications;
}
let chosen: string | null = params.get("mockAddresses") === "on" ||
  (mockAddressScenario && addressScenario !== "addresses-off" && !guidedAddressSetup) ? NAME : null;
let autoNewApps = !manualAddressList;

/** Applies the install default at completion so later setting changes leave this app alone. */
export function recordMockAppAddress(id: string): void {
  mockInstallAddress(id, !chosen || autoNewApps);
}

type SetupInput = { tunnel: boolean; token: boolean; publications: readonly PublicationDto[]; publish: (name: string) => void; apps: () => AppDto[] };

/** The protected name in the mock, also used by the publication removal endpoint. */
export function mockChosenName(): string | null { return chosen; }

function examples(name: string, zone: string) {
  const label = name === zone ? "laros" : name.split(".")[0] ?? "laros";
  return ["movie-night", "dns-shield", "home-brain"].map((appId) => ({ appId, hostname: `${appId}-${label}.${zone}`, sample: false }));
}

/** Fixture data for setup, preview and on/off. This never makes a Cloudflare call. */
export function mockAppAddressRoute(method: string, url: URL, body: Record<string, unknown>, input: SetupInput): Response | undefined {
  const base = "/api/v1/cloudflare/app-addresses";
  if (!url.pathname.startsWith(base)) return undefined;
  const published = input.publications.filter((item) => item.routeId === null);
  if (url.pathname === `${base}/setup`) {
    const proposal = published[0] ? { kind: "published" as const, hostname: published[0].hostname }
      : params.get("mockAddresses") === "manual" ? { kind: "handMade" as const, hostname: MANUAL, service: SERVICE }
      : { kind: "new" as const, hostname: NAME };
    const setup: AppAddressSetupDto = { missingTunnel: !input.tunnel, missingToken: !input.token,
      zones: input.tunnel && input.token ? [
        { zone: "example.com", supported: true, proposal },
        ...(guidedAddressSetup ? [] : [{ zone: "other.example.com", supported: true, proposal: { kind: "new" as const, hostname: "laros.other.example.com" } }]),
      ] : [] };
    return json(200, setup);
  }
  if (url.pathname === `${base}/setup/preview`) {
    return json(200, examples(url.searchParams.get("hostname") ?? NAME, url.searchParams.get("zone") ?? "example.com"));
  }
  const zone = mockAddressZone(chosen);
  const inventory = input.apps();
  if (url.pathname === `${base}/new-apps` && method === "PUT") {
    if (!chosen) return failure(409, "app_address_feature_off", "App addresses are off");
    if (typeof body.enabled !== "boolean") return failure(400, "invalid", "Expected an enabled setting");
    autoNewApps = body.enabled;
    return noContent();
  }
  const apps = mockAddressRows(inventory, chosen, input.publications);
  if (url.pathname !== base) return mockAddressEdit(method, url.pathname, body, apps, zone);
  if (method === "DELETE") { chosen = null; return noContent(); }
  if (method === "PUT") {
    if (!body.confirmExposure) return failure(400, "app_addresses_confirmation_required", "Confirmation required");
    const name = String(body.hostname);
    if (chosen === name) return noContent();
    if (!published.some((item) => item.hostname === name)) {
      if (name === MANUAL && !body.confirmAdoption) return json(400, { code: "app_addresses_adoption_confirmation_required", params: { host: name } });
      if (name !== MANUAL && !body.createName) return failure(400, "app_addresses_name_not_published", "Name not published");
      input.publish(name);
    }
    chosen = name;
    autoNewApps = body.autoNewApps !== false;
    if (!autoNewApps) mockDisableInstalledAddresses(inventory);
    return noContent();
  }
  const state: AppAddressesDto = {
    enabled: chosen !== null, autoNewApps: chosen ? autoNewApps : true, chosen, zone,
    apps, handMadeKnown: input.token && input.tunnel && addressScenario !== "addresses-unknown",
    choices: chosen ? [{ hostname: chosen, handMade: false, service: null }] : [
      ...published.map((item) => ({ hostname: item.hostname, handMade: false, service: null })),
      ...(params.get("mockAddresses") === "manual" ? [{ hostname: MANUAL, handMade: true, service: SERVICE }] : []),
    ],
    addresses: apps.flatMap((row) => row.state === "active" && row.hostname ? [{ appId: row.appId, hostname: row.hostname }] : []),
  };
  return json(200, state);
}

/** The LarOS display address requested by an authenticated app-details lookup. */
export function mockDisplayAddress(app: AppDto): AppDto["displayAddress"] {
  const row = mockAddressRows([app], chosen, mockPublications)[0];
  return row?.hostname ? { hostname: row.hostname, published: row.state === "published" } : undefined;
}

/** Make a mock visit behave like a public LarOS name when requested by the demo URL. */
export function mockTunnelOverview(overview: AppsOverviewDto): AppsOverviewDto {
  if (mockAddressScenario) {
    const rows = mockAddressRows(overview.apps, chosen, mockPublications);
    return { ...overview, throughTunnel: true, apps: overview.apps.map((app, index) => {
      const row = rows[index];
      const publicAccess = row?.state === "published" ? "publication" : row?.state === "active" ? "automatic" : "unavailable";
      return { ...app, publicHost: publicAccess === "unavailable" ? null : row?.hostname ?? null, publicAccess };
    }) };
  }
  if (params.get("mockTunnelPage") !== "1") return overview;
  const zone = mockAddressZone(chosen);
  const automatic = chosen && zone ? examples(chosen, zone) : [];
  return { ...overview, throughTunnel: true, apps: overview.apps.map((app) => {
    if (app.id === "home-brain") return { ...app, webScheme: "https", publicHost: null, publicAccess: "unavailable" };
    if (app.id === "photo-vault") return { ...app, publicHost: "photos.example.com", publicAccess: "publication" };
    const hostname = automatic.find((address) => address.appId === app.id)?.hostname;
    return { ...app, publicHost: hostname ?? null, publicAccess: hostname ? "automatic" : "unavailable" };
  }) };
}
