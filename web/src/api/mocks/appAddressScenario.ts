/** Address-specific Cloudflare fixtures share the normal connection and app inventory mocks. */
export const addressScenario = new URLSearchParams(globalThis.location?.search).get("mockCloudflare");
export const mockAddressScenario = addressScenario?.startsWith("addresses-") ?? false;
export const manualAddressList = addressScenario === "addresses-all-off";
export const guidedAddressSetup = addressScenario === "addresses-guided";

export const extraAddressApps = mockAddressScenario ? [
  { id: "backup-worker", name: "Backup Worker", port: null },
  { id: "radio", name: "Home Radio", port: 8090 },
  { id: "photo-vault", name: "Photo Vault", port: 2283 },
  { id: "archive", name: "Document Archive", port: 8091 },
  { id: "reader", name: "Reader with a longer name for the narrow settings window", port: 8092 },
] : [];


/** Finds the selected domain among the domains supported by the connection fixture. */
export function mockAddressZone(name: string | null): string | null {
  return ["other.example.com", "example.com"].find((zone) => name === zone || name?.endsWith(`.${zone}`)) ?? null;
}
