import type { AppDto } from "../generated/AppDto";
import type { AppAddressRowDto } from "../generated/AppAddressRowDto";
import type { PublicationDto } from "../generated/PublicationDto";
import { addressScenario, manualAddressList, mockAddressScenario, mockAddressZone } from "./appAddressScenario";
import { failure, json, noContent } from "./respond";

type InventoryApp = Pick<AppDto, "id" | "name" | "icon" | "webPort" | "webScheme">;
type Preference = { label: string | null; enabled: boolean };
const settings = new Map<string, Preference>();
const defaultPreference: Preference = { label: null, enabled: !manualAddressList };
if (["addresses-custom", "addresses-all"].includes(addressScenario ?? "")) {
  settings.set("movie-night", { label: "tv", enabled: true });
}
if (mockAddressScenario) settings.set("dns-shield", { label: null, enabled: false });
if (["addresses-all", "addresses-ignored"].includes(addressScenario ?? "")) {
  settings.set("reader", { label: "laros", enabled: true });
}

/** Records the default in effect when a mock app finishes installing. */
export function mockInstallAddress(id: string, enabled: boolean): void {
  settings.set(id, { label: null, enabled });
}

/** Drops the saved name and enabled choice when the mock app is removed. */
export function mockRemoveAddress(id: string): void {
  settings.delete(id);
}

/** Applies manual activation to the current inventory while preserving saved labels. */
export function mockDisableInstalledAddresses(apps: readonly InventoryApp[]): void {
  for (const app of apps) settings.set(app.id, { label: settings.get(app.id)?.label ?? null, enabled: false });
}

const manualNames: Readonly<Record<string, string[]>> = {
  "movie-night": ["movies.example.com", "watch.example.com"],
  "dns-shield": ["dns.example.com"],
  "home-brain": ["smart-home.example.com"],
  radio: ["radio.example.com"],
  ...(addressScenario === "addresses-uninstall" ? { "photo-vault": ["direct-photos.example.com"] } : {}),
};

function rowFor(app: InventoryApp, domain: string | null, publications: readonly PublicationDto[]): AppAddressRowDto {
  const { label, enabled } = settings.get(app.id) ?? defaultPreference;
  const zone = mockAddressZone(domain);
  const laros = domain === zone ? "laros" : domain?.split(".")[0];
  const automatic = zone ? `${app.id}-${laros}.${zone}` : null;
  const ignoredLabel = label === "laros" ? label : null;
  const custom = Boolean(label && !ignoredLabel);
  const handMadeHostnames = mockAddressScenario && !manualAddressList && addressScenario !== "addresses-unknown" ? manualNames[app.id] ?? [] : [];
  const base = { handMadeHostnames, appId: app.id, name: app.name, icon: app.icon, label, ignoredLabel, custom: false, hostname: null, automaticHostname: automatic };
  if (app.id === "photo-vault" && publications.some((p) => p.hostname === "photos.example.com")) {
    return { ...base, state: "published", hostname: "photos.example.com", reason: null };
  }
  if (!app.webPort) return { ...base, state: "noWebPage", reason: "noWebPage" };
  if (app.webScheme === "https") return { ...base, state: "httpsOnly", reason: "httpsOnly" };
  if (!domain) return { ...base, state: "off", reason: "featureOff" };
  if (!enabled) return { ...base, state: "off", reason: "disabled" };
  if (app.id === "archive" && !label) return { ...base, automaticHostname: null, state: "off", reason: "conflict" };
  return { ...base, state: "active", custom, hostname: custom ? `${label}.${zone}` : automatic, reason: null };
}

/** Builds the administrative list from the same installed apps used for open links. */
export function mockAddressRows(apps: readonly InventoryApp[], chosen: string | null, publications: readonly PublicationDto[]): AppAddressRowDto[] {
  return apps.map((app) => rowFor(app, chosen, publications));
}

/** Keeps per-app edits for the life of the mock session. */
export function mockAddressEdit(method: string, path: string, body: Record<string, unknown>, rows: AppAddressRowDto[], zone: string | null): Response | undefined {
  const match = /^\/api\/v1\/cloudflare\/app-addresses\/([^/]+)\/(label(?:\/preview)?|enabled)$/.exec(path);
  if (!match) return undefined;
  const id = decodeURIComponent(match[1] ?? "");
  const row = rows.find((item) => item.appId === id);
  if (!row) return failure(404, "not_found", "App not found");
  if (!zone) return failure(400, "app_address_feature_off", "App addresses are off");
  const current = settings.get(id) ?? defaultPreference;
  if (method === "PUT" && match[2] === "enabled") {
    settings.set(id, { ...current, enabled: body.enabled === true });
    return noContent();
  }
  if (method === "DELETE" && match[2] === "label") {
    settings.set(id, { ...current, label: null });
    return noContent();
  }
  const label = String(body.label ?? "").toLowerCase();
  if (!/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(label) || label.slice(2, 4) === "--") {
    return failure(400, "app_address_label_invalid", "Invalid name");
  }
  if (["laros", "larosapp", "www"].includes(label)) return failure(400, "app_address_label_reserved", "Reserved name");
  if ((addressScenario === "addresses-save-conflict" && label === "tv") || rows.some((other) => other.appId !== id &&
    (other.label === label || other.automaticHostname === `${label}.${zone}`))) {
    return failure(409, "app_address_taken", "Address already in use");
  }
  if (addressScenario === "addresses-save-unreachable") return failure(409, "app_address_cannot_check", "Cloudflare unavailable");
  if (match[2] === "label/preview") return json(200, { hostname: `${label}.${zone}` });
  settings.set(id, { ...current, label });
  return noContent();
}
