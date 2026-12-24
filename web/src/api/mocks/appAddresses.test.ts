// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from "vitest";
import type { AppAddressesDto } from "../generated/AppAddressesDto";
import type { AppsOverviewDto } from "../generated/AppsOverviewDto";
import type { JobDto } from "../generated/JobDto";

const BASE = "/api/v1/cloudflare/app-addresses";
const item = `${BASE}/movie-night`;

async function backend(scenario: string) {
  vi.resetModules();
  window.history.replaceState(null, "", `/?mockCloudflare=${scenario}`);
  const { remoteAccessMock } = await import("./remoteAccess");
  const { appsMockRoute } = await import("../mockApps");
  const { mockJobsNow, startMockJob } = await import("../mockJobs");
  return {
    route: async (method = "GET", path = BASE, body?: unknown) => {
      const response = await remoteAccessMock(method, new URL(path, "https://example.com"), body);
      if (!(response instanceof Response)) throw new Error("Missing address response");
      return response;
    },
    overview: () => appsMockRoute("GET", new URL("https://example.com/api/v1/apps")) as AppsOverviewDto,
    jobs: mockJobsNow,
    start: startMockJob,
  };
}

const list = async (mock: Awaited<ReturnType<typeof backend>>) => (await mock.route()).json() as Promise<AppAddressesDto>;

afterEach(() => { window.history.replaceState(null, "", "/"); vi.useRealTimers(); });

it("shows every state together, with a real installed app behind every row", async () => {
  const mock = await backend("addresses-all");
  const data = await list(mock);
  expect(new Set(data.apps.map((app) => app.state))).toEqual(new Set(["active", "off", "noWebPage", "httpsOnly", "published"]));
  expect(data.apps.map((app) => app.appId)).toEqual(mock.overview().apps.map((app) => app.id));
  expect(data.apps.find((app) => app.appId === "reader")?.ignoredLabel).toBe("laros");
  expect(data.apps.find((app) => app.appId === "archive")?.reason).toBe("conflict");
  expect(data.apps.find((app) => app.appId === "movie-night")).toMatchObject({
    state: "active", hostname: "tv.example.com", handMadeHostnames: ["movies.example.com", "watch.example.com"],
  });
  expect(data.apps.find((app) => app.appId === "dns-shield")).toMatchObject({
    state: "off", hostname: null, handMadeHostnames: ["dns.example.com"],
  });
  expect(data.apps.find((app) => app.appId === "home-brain")).toMatchObject({
    state: "httpsOnly", hostname: null, handMadeHostnames: ["smart-home.example.com"],
  });
});

it("keeps edits in memory and changes the apps overview's open URL", async () => {
  const mock = await backend("addresses-custom");
  expect((await mock.route("PUT", `${item}/label`, { label: "screen" })).status).toBe(204);
  expect(mock.overview().apps.find((app) => app.id === "movie-night")?.publicHost).toBe("screen.example.com");
  expect((await mock.route("PUT", `${item}/enabled`, { enabled: false })).status).toBe(204);
  expect(mock.overview().apps.find((app) => app.id === "movie-night")?.publicHost).toBeNull();
  expect((await mock.route("PUT", `${item}/enabled`, { enabled: true })).status).toBe(204);
  expect((await mock.route("DELETE", `${item}/label`)).status).toBe(204);
  expect(mock.overview().apps.find((app) => app.id === "movie-night")?.publicHost).toBe("movie-night-laros.example.com");
});

it.each([
  ["addresses-save-conflict", "app_address_taken"],
  ["addresses-save-unreachable", "app_address_cannot_check"],
])("returns the expected saving error in %s", async (scenario, code) => {
  const mock = await backend(scenario);
  const response = await mock.route("PUT", `${item}/label`, { label: "tv" });
  expect(response.status).toBe(409);
  expect(await response.json()).toMatchObject({ code });
});

it("supports feature off, ignored names, unavailable manual rules and a completed install", async () => {
  expect((await list(await backend("addresses-off"))).enabled).toBe(false);
  const unchecked = await list(await backend("addresses-unknown"));
  expect(unchecked.handMadeKnown).toBe(false);
  expect(unchecked.apps.every((app) => app.handMadeHostnames.length === 0)).toBe(true);
  const ignored = await list(await backend("addresses-ignored"));
  expect(ignored.apps.find((app) => app.appId === "reader")?.ignoredLabel).toBe("laros");
  vi.useFakeTimers();
  const install = await backend("addresses-install");
  vi.advanceTimersByTime(6_000);
  expect(install.jobs().some((job: JobDto) => job.appId === "notes-hub" && job.phase === "done")).toBe(true);
  expect((await list(install)).apps.find((app) => app.appId === "notes-hub")?.hostname).toBe("notes-hub-laros.example.com");
});

it("prepares a wildcard from guided setup without assigning addresses", async () => {
  const mock = await backend("addresses-guided");
  expect((await list(mock)).enabled).toBe(false);
  const setup = await (await mock.route("GET", `${BASE}/setup`)).json();
  expect(setup.zones).toHaveLength(1);
  expect((await mock.route("PUT", BASE, {
    hostname: "laros.example.com", createName: true, confirmExposure: true, autoNewApps: false,
  })).status).toBe(204);
  const data = await list(mock);
  expect(data).toMatchObject({ enabled: true, autoNewApps: false, addresses: [] });
  expect(data.apps.some((app) => app.reason === "disabled")).toBe(true);
});

it("uses the switch for subsequent installs and keeps existing apps off", async () => {
  vi.useFakeTimers();
  const mock = await backend("addresses-all-off");
  const getRow = async (id: string) => (await list(mock)).apps.find((app) => app.appId === id);
  const finish = (id: string, kind: "install" | "remove") => {
    mock.start(id, kind);
    vi.advanceTimersByTime(16_000);
    mock.jobs();
  };
  const initial = await list(mock);
  expect(initial).toMatchObject({ enabled: true, autoNewApps: false, addresses: [] });
  expect(initial.apps.every((app) => !app.hostname && !app.handMadeHostnames.length)).toBe(true);
  finish("notes-hub", "install");
  expect(await getRow("notes-hub")).toMatchObject({ state: "off", reason: "disabled", hostname: null });

  expect((await mock.route("PUT", `${BASE}/new-apps`, { enabled: true })).status).toBe(204);
  expect(await getRow("notes-hub")).toMatchObject({ state: "off", hostname: null });
  finish("notes-hub", "remove");
  finish("notes-hub", "install");
  expect(await getRow("notes-hub")).toMatchObject({ state: "active", hostname: "notes-hub-laros.example.com" });
  expect(await getRow("movie-night")).toMatchObject({ state: "off", hostname: null });
});

it("gives Photo Vault published names with both kinds of DNS and a hand-made name", async () => {
  const mock = await backend("addresses-uninstall");
  const routes = await (await mock.route("GET", "/api/v1/gateway/routes")).json() as { id: number; appId: string }[];
  const names = await (await mock.route("GET", "/api/v1/cloudflare/publications")).json() as { routeId: number; createdDnsRecord: boolean }[];
  const ids = new Set(routes.filter((route) => route.appId === "photo-vault").map((route) => route.id));
  expect(names.filter((name) => ids.has(name.routeId)).map((name) => name.createdDnsRecord)).toEqual([true, false]);
  expect((await list(mock)).apps.find((app) => app.appId === "photo-vault")?.handMadeHostnames)
    .toEqual(["direct-photos.example.com"]);
});

it.each([["public-names", "apiKey"], ["public-names-no-credential", "none"]])(
  "keeps the orphaned public name in %s with the expected credential", async (scenario, credential) => {
    const mock = await backend(scenario);
    expect(await (await mock.route("GET", "/api/v1/cloudflare/tunnel")).json()).toMatchObject({ configured: true, credential });
    const names = await (await mock.route("GET", "/api/v1/cloudflare/publications")).json() as { routeId: number; hostname: string }[];
    const routes = await (await mock.route("GET", "/api/v1/gateway/routes")).json() as { id: number }[];
    const old = names.find((name) => name.hostname === "archive.example.com");
    expect(old).toBeDefined();
    expect(routes.some((route) => route.id === old?.routeId)).toBe(false);
  },
);
