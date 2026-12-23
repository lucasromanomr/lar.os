// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from "vitest";

afterEach(() => {
  vi.resetModules();
  window.history.replaceState(null, "", "/");
});

async function visit(scenario: string) {
  window.history.replaceState(null, "", `/?open=settings&mockCloudflare=${scenario}`);
  const mock = await import("./cloudflareConnection");
  return {
    tunnel: mock.mockCloudflareTunnel(),
    call: async (path: string, body: Record<string, unknown>) => {
      const response = mock.mockCloudflareConnection("POST", new URL(`https://example.com/api/v1/cloudflare/${path}`), body);
      return response?.json();
    },
  };
}

it.each([
  ["empty", false, false, false],
  ["oauth", false, true, false],
  ["accounts", false, false, false],
  ["tunnel", false, false, false],
  ["connected", true, true, false],
  ["reconnect", true, true, true],
  ["permission", false, false, false],
  ["no-domain", false, false, false],
])("loads the %s switch with the expected overview", async (scenario, configured, oauthAvailable, reconnectNeeded) => {
  const { tunnel } = await visit(scenario);
  expect(tunnel).toMatchObject({ configured, oauthAvailable, reconnectNeeded });
});

it.each([
  ["empty", { kind: "connected" }],
  ["accounts", { kind: "chooseAccount" }],
  ["tunnel", { kind: "chooseTunnel" }],
  ["permission", { code: "cloudflare_tunnel_permission" }],
  ["no-domain", { code: "cloudflare_no_active_zone" }],
])("serves the %s connection state", async (scenario, answer) => {
  const { call } = await visit(scenario);
  expect(await call("connect", { apiToken: "example-key" })).toMatchObject(answer);
});

it("supports mock OAuth completion and cancellation without contacting Cloudflare", async () => {
  const { call } = await visit("oauth");
  expect(await call("oauth/start", { returnTo: "https://example.com" })).toEqual({ authorizationUrl: "https://example.com/" });
  expect(await call("oauth/finish", { error: "access_denied", state: "example-state" })).toEqual({ code: "cloudflare_oauth_denied" });
  expect(await call("oauth/finish", { code: "example-code", state: "example-state" })).toMatchObject({ kind: "connected", tunnel: { credential: "oauth" } });
});
