// @vitest-environment happy-dom
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { jobsApi } from "@/api/appJobs";
import type { AppDto } from "@/api/generated/AppDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { appAddressesApi, cloudflareApi, routesApi } from "@/api/remoteAccess";
import { setCurrentUser } from "@/auth/currentUser";
import { t } from "@/i18n";
import * as appEvents from "@/lib/appJobs/appEvents";
import { fixture } from "../../settings/remote/appAddresses/testAddressFixture";
import { RemoveDialog } from "./RemoveDialog";

const app: AppDto = {
  id: "notes", name: "Notes", icon: null, publicHost: null, customIcon: false, customName: false,
  openInWindow: false, webPort: 8080, webPath: "/", webScheme: "http", source: { kind: "custom" },
  version: null, installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
};
const tunnel: TunnelDto = { configured: true, tunnelId: "example", tunnelName: null, accountName: null, connector: "running",
  apiTokenConfigured: true, credential: "apiKey", reconnectNeeded: false, oauthAvailable: false, connections: null, createdByLaros: true };

function mockNames() {
  const routes = vi.spyOn(routesApi, "list").mockResolvedValue([1, 2].map((id) => ({
    id, hostname: `notes-${id}.example.com`, target: "http://127.0.0.1:8080", gate: true, enabled: true, appId: app.id,
  })));
  const publications = vi.spyOn(cloudflareApi, "publications").mockResolvedValue([1, 2].map((id) => ({
    id, hostname: `notes-${id}.example.com`, url: `https://notes-${id}.example.com`, routeId: id, createdRoute: id === 1, createdDnsRecord: id === 1,
  })));
  const readTunnel = vi.spyOn(cloudflareApi, "tunnel").mockResolvedValue(tunnel);
  const addresses = vi.spyOn(appAddressesApi, "read").mockResolvedValue({
    enabled: true, autoNewApps: true, chosen: "home.example.com", zone: "example.com", choices: [], addresses: [],
    apps: [{ ...fixture, handMadeHostnames: ["hand-made.example.com"] }], handMadeKnown: true,
  });
  const remove = vi.spyOn(jobsApi, "remove").mockResolvedValue({ jobId: 4, appId: app.id });
  vi.spyOn(appEvents, "noteStarted").mockImplementation(() => {});
  return { routes, publications, readTunnel, addresses, remove };
}

afterEach(() => { cleanup(); setCurrentUser(null); vi.restoreAllMocks(); });

it("loads only after opening and shows published and hand-made names and DNS ownership", async () => {
  const mocks = mockNames();
  const view = render(<RemoveDialog app={app} open={false} onOpenChange={() => {}} />);
  expect(mocks.publications).not.toHaveBeenCalled();
  expect(mocks.addresses).not.toHaveBeenCalled();
  expect(mocks.readTunnel).not.toHaveBeenCalled();
  expect(mocks.routes).not.toHaveBeenCalled();
  view.rerender(<RemoveDialog app={app} open onOpenChange={() => {}} />);
  const published = await screen.findByText("notes-1.example.com");
  const reused = screen.getByText("notes-2.example.com");
  expect(await within(published.closest("li")!).findByText(t("installed.removeDialog.tryRuleAndDns"))).toBeTruthy();
  expect(within(reused.closest("li")!).getByText(t("installed.removeDialog.tryRule"))).toBeTruthy();
  expect(screen.getByRole("heading", { name: t("installed.removeDialog.handMade") })).toBeTruthy();
  expect(screen.getByText("hand-made.example.com")).toBeTruthy();
});

it.each([{ credential: "none" } as const, { reconnectNeeded: true }])("allows removal and explains pending Cloudflare names with %o", async (state) => {
  const { readTunnel, remove } = mockNames();
  readTunnel.mockResolvedValue({ ...tunnel, ...state });
  const onOpenChange = vi.fn();
  render(<RemoveDialog app={app} open onOpenChange={onOpenChange} />);
  expect(await screen.findAllByText(t("installed.removeDialog.cloudflarePending"))).toHaveLength(2);
  await userEvent.setup().click(screen.getByRole("button", { name: t("installed.remove") }));
  await waitFor(() => expect(remove).toHaveBeenCalledExactlyOnceWith(app.id, false));
  expect(onOpenChange).toHaveBeenCalledWith(false);
});

it("allows removal with a failed route lookup and a pending Cloudflare check", async () => {
  const { routes, addresses, remove } = mockNames();
  routes.mockRejectedValue(new Error("Routes unavailable"));
  addresses.mockImplementation(() => new Promise(() => {}));
  render(<RemoveDialog app={app} open onOpenChange={() => {}} />);
  expect((await screen.findByRole("status")).textContent).toBe(t("installed.removeDialog.namesIncomplete"));
  expect(screen.queryByText("notes-1.example.com")).toBeNull();
  await userEvent.setup().click(screen.getByRole("button", { name: t("installed.remove") }));
  expect(remove).toHaveBeenCalledOnce();
});

it("does not claim the hand-made check found nothing when its result is unknown", async () => {
  const { addresses } = mockNames();
  addresses.mockResolvedValue({ ...await appAddressesApi.read(), handMadeKnown: false });
  render(<RemoveDialog app={app} open onOpenChange={() => {}} />);
  expect(await screen.findByText(t("installed.removeDialog.namesIncomplete"))).toBeTruthy();
  expect(screen.queryByRole("heading", { name: t("installed.removeDialog.handMade") })).toBeNull();
});

it("keeps the simple dialog when both lookups find no names", async () => {
  const { publications, addresses } = mockNames();
  publications.mockResolvedValue([]);
  addresses.mockResolvedValue({ ...await appAddressesApi.read(), apps: [{ ...fixture }] });
  render(<RemoveDialog app={app} open onOpenChange={() => {}} />);
  await waitFor(() => expect(publications).toHaveBeenCalledTimes(1));
  expect(screen.getAllByRole("heading")).toHaveLength(1);
  expect(screen.queryByRole("status")).toBeNull();
});

it("does not fetch administrative names for members", () => {
  setCurrentUser({ role: "member", username: "member" });
  const { publications, readTunnel, addresses, routes } = mockNames();
  render(<RemoveDialog app={app} open onOpenChange={() => {}} />);
  expect(publications).not.toHaveBeenCalled();
  expect(readTunnel).not.toHaveBeenCalled();
  expect(addresses).not.toHaveBeenCalled();
  expect(routes).not.toHaveBeenCalled();
});

it("still shows known hand-made names when the publications lookup fails", async () => {
  const { publications } = mockNames();
  publications.mockRejectedValue(new Error("Publications unavailable"));
  render(<RemoveDialog app={app} open onOpenChange={() => {}} />);
  expect(await screen.findByText("hand-made.example.com")).toBeTruthy();
  expect(screen.getByText(t("installed.removeDialog.namesIncomplete"))).toBeTruthy();
});
