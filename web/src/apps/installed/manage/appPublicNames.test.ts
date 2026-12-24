import { expect, it } from "vitest";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { RouteDto } from "@/api/generated/RouteDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { fixture } from "../../settings/remote/appAddresses/testAddressFixture";
import { removalNameDetail, splitRemovalNames } from "./appPublicNames";

const route: RouteDto = { id: 1, appId: "notes", hostname: "notes.example.com", target: "http://127.0.0.1:8080", gate: true, enabled: false };
const publication: PublicationDto = { id: 1, hostname: route.hostname, url: `https://${route.hostname}`, routeId: 1, createdRoute: false, createdDnsRecord: false };
const addresses: AppAddressesDto = { enabled: false, autoNewApps: true, zone: null, chosen: null, choices: [], addresses: [], handMadeKnown: true,
  apps: [{ ...fixture, handMadeHostnames: ["by-hand.example.com"] }, { ...fixture, appId: "other", handMadeHostnames: ["other.example.com"] }] };
const tunnel: TunnelDto = { configured: true, tunnelId: "example", tunnelName: null, accountName: null, connector: "running",
  apiTokenConfigured: true, credential: "apiKey", reconnectNeeded: false, oauthAvailable: false, connections: null, createdByLaros: true };

it("splits names by route ownership and the app's hand-made list", () => {
  expect(splitRemovalNames("notes", [route, { ...route, id: 2, appId: "other" }], [
    publication, { ...publication, id: 2, routeId: 2 }, { ...publication, id: 3, routeId: 3 }, { ...publication, id: 4, routeId: null },
  ], addresses)).toEqual({ published: [publication], handMade: ["by-hand.example.com"] });
  expect(splitRemovalNames("notes", [route], [publication], { ...addresses, handMadeKnown: false }))
    .toEqual({ published: [publication], handMade: [] });
});

it("distinguishes DNS ownership and credential or tunnel state", () => {
  const owned = { ...publication, createdDnsRecord: true };
  const disconnected = { ...tunnel, configured: false, credential: "none" } as const;
  expect(removalNameDetail(publication, tunnel)).toBe("installed.removeDialog.tryRule");
  expect(removalNameDetail(owned, tunnel)).toBe("installed.removeDialog.tryRuleAndDns");
  expect(removalNameDetail(publication, { ...tunnel, reconnectNeeded: true })).toBe("installed.removeDialog.cloudflarePending");
  expect(removalNameDetail(owned, disconnected)).toBe("installed.removeDialog.cloudflarePending");
  expect(removalNameDetail(publication, disconnected)).toBe("installed.removeDialog.cloudflareStays");
  expect(removalNameDetail(owned, { ...tunnel, configured: false })).toBe("installed.removeDialog.tryDns");
});
