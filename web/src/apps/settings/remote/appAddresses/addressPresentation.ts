import type { AppDto } from "@/api/generated/AppDto";
import type { AppAddressRowDto } from "@/api/generated/AppAddressRowDto";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";

/** The repeated address row uses only fields known to the signed-in viewer. */
export type AddressRow = AppAddressRowDto;

/** The configured domain remains available even when all the app addresses are off. */
export function addressSuffix(addresses: Pick<AppAddressesDto, "zone">): string | null {
  return addresses.zone ? `.${addresses.zone}` : null;
}

/** Members can open or copy their allowed LarOS address, including from LAN details. */
export function memberAddress(app: Pick<AppDto, "id" | "name" | "icon" | "publicHost" | "publicAccess" | "displayAddress">): AddressRow | null {
  const host = app.displayAddress?.hostname ?? app.publicHost;
  if (!host) return null;
  const published = app.displayAddress?.published ?? (app.publicAccess === "publication");
  return { appId: app.id, name: app.name, icon: app.icon, state: published ? "published" : "active",
    hostname: host, automaticHostname: null, custom: false, label: null, ignoredLabel: null, reason: null, handMadeHostnames: [] };
}

/** The address shown in the preview uses the same case normalization as saving. */
export function typedName(value: string): string {
  return value.trim().toLowerCase();
}

/** A name is editable only when LarOS manages the app address. */
export function canName(row: AddressRow): boolean {
  return row.state === "active" || (row.state === "off" && row.reason !== "featureOff" && (row.reason === "conflict" || Boolean(row.ignoredLabel)));
}


/** Opens the app's page while the displayed and copied address stays the host. */
export function addressOpenUrl(address: string, page = "/"): string {
  if (!page || page === "/") return address;
  return address + (page.startsWith("/") ? page : `/${page}`);
}
