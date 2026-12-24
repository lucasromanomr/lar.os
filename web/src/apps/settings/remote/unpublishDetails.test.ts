import { expect, it } from "vitest";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { unpublishDetails } from "./unpublishDetails";

const publication: PublicationDto = { id: 1, hostname: "notes.example.com", url: "https://notes.example.com", routeId: 1, createdRoute: true, createdDnsRecord: true };
const tunnel: TunnelDto = { configured: true, tunnelId: "example", tunnelName: null, accountName: null, connector: "running",
  apiTokenConfigured: true, credential: "apiKey", reconnectNeeded: false, oauthAvailable: false, connections: null, createdByLaros: true };

it("keeps local removal available with no credential and blocks it with a reconnect requirement", () => {
  expect(unpublishDetails(publication, { ...tunnel, credential: "none" })).toEqual({ canRemove: true, copy: [
    "settings.remote.unpublishOwnedRoute", "settings.remote.unpublishNoCredential",
  ] });
  expect(unpublishDetails(publication, { ...tunnel, reconnectNeeded: true })).toEqual({ canRemove: false, copy: ["settings.remote.unpublishReconnect"] });
  expect(unpublishDetails(publication, null).canRemove).toBe(false);
});

it("describes DNS cleanup with a key even without a tunnel, and preserves reused DNS", () => {
  expect(unpublishDetails(publication, { ...tunnel, configured: false }).copy)
    .toContain("settings.remote.unpublishOwnedDns");
  expect(unpublishDetails({ ...publication, createdRoute: false, createdDnsRecord: false }, tunnel).copy)
    .toEqual(["settings.remote.unpublishLocal", "settings.remote.unpublishRule", "settings.remote.unpublishReusedDns"]);
});
