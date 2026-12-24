// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { appAddressesApi, certificatesApi, cloudflareApi, routesApi, tailscaleApi } from "@/api/remoteAccess";
import { wireguardApi } from "@/api/wireguard";
import { t } from "@/i18n";
import { CloudflareReturnContext } from "./cloudflare/connectionResult";
import { RemoteAccessPage } from "./RemoteAccessPage";

vi.mock("./LocalHttpsGroup", () => ({ LocalHttpsGroup: () => null }));
vi.mock("./ddns/DdnsGroup", () => ({ DdnsGroup: () => null }));
vi.mock("./TailscaleGroup", () => ({ TailscaleGroup: () => null }));
vi.mock("./wireguard/WireguardGroup", () => ({ WireguardGroup: () => null }));

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

function fixtures(alreadyOn = false) {
  let configured = alreadyOn;
  let token = alreadyOn;
  const status = (): TunnelDto => ({
    configured, tunnelId: configured ? "example" : null,
    tunnelName: configured && token ? "Example tunnel" : null, accountName: null,
    connector: configured ? "running" : "absent", apiTokenConfigured: token,
    credential: token ? "apiKey" : "none", reconnectNeeded: false, oauthAvailable: false,
    connections: null, createdByLaros: false,
  });
  vi.spyOn(cloudflareApi, "tunnel").mockImplementation(async () => status());
  vi.spyOn(cloudflareApi, "setTunnel").mockImplementation(async () => { configured = true; return status(); });
  vi.spyOn(certificatesApi, "saveCloudflareToken").mockImplementation(async () => { token = true; });
  vi.spyOn(certificatesApi, "acme").mockImplementation(async () => ({
    domain: null, email: null, staging: false, method: "dns01", cloudflareTokenSaved: token,
  }));
  vi.spyOn(certificatesApi, "list").mockResolvedValue([]);
  vi.spyOn(cloudflareApi, "publications").mockResolvedValue([]);
  vi.spyOn(routesApi, "list").mockResolvedValue([]);
  vi.spyOn(tailscaleApi, "status").mockRejectedValue(new Error("fixture disabled"));
  vi.spyOn(wireguardApi, "status").mockRejectedValue(new Error("fixture disabled"));
  vi.spyOn(appAddressesApi, "read").mockResolvedValue({
    enabled: alreadyOn, autoNewApps: true, chosen: alreadyOn ? "laros.example.com" : null, zone: alreadyOn ? "example.com" : null, choices: [], addresses: [], apps: [], handMadeKnown: true,
  });
  return vi.spyOn(appAddressesApi, "setup").mockResolvedValue({
    missingToken: false, missingTunnel: false,
    zones: [{ zone: "example.com", supported: true, proposal: { kind: "new", hostname: "laros.example.com" } }],
  });
}

async function saveCredential(kind: "tunnel" | "token") {
  const group = document.querySelector('[data-anchor="settings.remote.tunnel"]');
  if (!(group instanceof HTMLElement)) throw new Error("Missing settings group");
  if (!within(group).queryByRole("button", { name: t("cloudflareConnect.hideAdvanced") })) {
    fireEvent.click(await within(group).findByRole("button", { name: t("cloudflareConnect.showAdvanced") }));
  }
  const name = kind === "tunnel" ? "settings.remote.turnOn" : "settings.remote.add";
  const button = await within(group).findByRole<HTMLButtonElement>("button", { name: t(name) });
  await waitFor(() => expect(button.disabled).toBe(false));
  fireEvent.click(button);
  const label = t(kind === "tunnel" ? "settings.remote.tunnel.token" : "settings.remote.cloudflareToken.label");
  const input = await screen.findByLabelText(label);
  fireEvent.change(input, { target: { value: "fixture-token" } });
  fireEvent.click(screen.getByRole("button", { name: t("common.save") }));
  await waitFor(() => expect(screen.queryByLabelText(label)).toBeNull());
}

it.each(["tunnel", "token"] as const)("offers setup after the second save when %s is saved first", async (first) => {
  const setup = fixtures();
  const { unmount } = render(<RemoteAccessPage />);
  await saveCredential(first);
  expect(setup).not.toHaveBeenCalled();
  await saveCredential(first === "tunnel" ? "token" : "tunnel");
  // The loading dialog is replaced by the form: wait for the form before clicking.
  await screen.findByRole("textbox", { name: t("appAddresses.name") });
  const dialog = screen.getByRole("dialog", { name: t("appAddresses.setup") });
  fireEvent.click(within(dialog).getByRole("button", { name: t("appAddresses.notNow") }));
  expect(screen.queryByRole("dialog")).toBeNull();
  unmount();
  render(<RemoteAccessPage />);
  const toggle = await screen.findByRole<HTMLButtonElement>("switch", { name: t("appAddresses.switch") });
  await waitFor(() => expect(toggle.disabled).toBe(false));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(setup).toHaveBeenCalledOnce();
  fireEvent.click(toggle);
  expect(await screen.findByRole("dialog", { name: t("appAddresses.setup") })).toBeTruthy();
});

it("does not reopen setup when a working key is replaced", async () => {
  const setup = fixtures(true);
  vi.mocked(appAddressesApi.read).mockResolvedValue({ enabled: false, autoNewApps: true, chosen: null, zone: null, choices: [], addresses: [], apps: [], handMadeKnown: true });
  render(<RemoteAccessPage />);
  fireEvent.click(await screen.findByRole("button", { name: t("cloudflareConnect.showAdvanced") }));
  // The connector token comes first, then the key.
  fireEvent.click(screen.getAllByRole("button", { name: t("settings.remote.replace") })[1]!);
  fireEvent.change(await screen.findByLabelText(t("settings.remote.cloudflareToken.label")), { target: { value: "fixture-token" } });
  const reads = vi.mocked(cloudflareApi.tunnel).mock.calls.length;
  fireEvent.click(screen.getByRole("button", { name: t("common.save") }));
  await waitFor(() => expect(vi.mocked(cloudflareApi.tunnel).mock.calls.length).toBeGreaterThan(reads));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(setup).not.toHaveBeenCalled();
});

it("does not offer setup when app addresses are already on", async () => {
  const setup = fixtures(true);
  render(<RemoteAccessPage />);
  await waitFor(() => expect(screen.getByRole("switch", { name: t("appAddresses.switch") }).getAttribute("aria-checked")).toBe("true"));
  expect(setup).not.toHaveBeenCalled();
});

it("places app addresses directly after Cloudflare and before public names", async () => {
  fixtures(true);
  render(<RemoteAccessPage />);
  const address = (await screen.findByRole("heading", { name: t("appAddresses.title") })).closest("section");
  expect(address?.previousElementSibling?.getAttribute("data-anchor")).toBe("settings.remote.tunnel");
  expect(address?.nextElementSibling?.querySelector("[data-anchor]")?.getAttribute("data-anchor")).toBe("settings.remote.publications");
});

it("shows the selected name's unpublish refusal", async () => {
  fixtures(true);
  vi.mocked(cloudflareApi.publications).mockResolvedValue([{
    id: 1, hostname: "laros.example.com", url: "https://laros.example.com",
    routeId: null, createdRoute: false, createdDnsRecord: true,
  }]);
  vi.spyOn(cloudflareApi, "unpublish").mockRejectedValue(new ApiError(409, "app_addresses_name_in_use", "ignored", { host: "laros.example.com" }));
  render(<RemoteAccessPage />);
  fireEvent.click(await screen.findByRole("button", { name: t("settings.remote.unpublishNamed", { name: "laros.example.com" }) }));
  const dialog = screen.getByRole("dialog");
  fireEvent.click(within(dialog).getByRole("button", { name: t("settings.remote.unpublishConfirm") }));
  expect((await within(dialog).findByRole("alert")).textContent).toBe(t("errors.appAddressesNameInUse", { host: "laros.example.com" }));
});

it("hands the connected tunnel to the existing setup without creating addresses before confirmation", async () => {
  const setup = fixtures();
  const empty = await cloudflareApi.tunnel();
  const connect = vi.spyOn(cloudflareApi, "connect").mockResolvedValue({
    kind: "connected", tunnel: { ...empty, configured: true, tunnelId: "example", credential: "apiKey",
      apiTokenConfigured: true, connector: "running", accountName: "Home account", tunnelName: "LarOS Home" },
  });
  vi.spyOn(appAddressesApi, "preview").mockResolvedValue([]);
  const enable = vi.spyOn(appAddressesApi, "enable").mockResolvedValue(undefined);
  render(<RemoteAccessPage />);
  expect(screen.queryByRole("button", { name: t("settings.remote.add") })).toBeNull();
  fireEvent.click(await screen.findByRole("button", { name: t("cloudflareConnect.title") }));
  fireEvent.change(screen.getByLabelText(t("cloudflareConnect.key")), { target: { value: "example-key" } });
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.continue") }));
  await screen.findByRole("textbox", { name: t("appAddresses.name") });
  const dialog = screen.getByRole("dialog", { name: t("appAddresses.setup") });
  expect(document.activeElement?.textContent).toBe(t("appAddresses.setup"));
  expect(connect).toHaveBeenCalledExactlyOnceWith({ apiToken: "example-key" });
  expect(setup).toHaveBeenCalledOnce();
  expect(enable).not.toHaveBeenCalled();
  expect(screen.queryByText(t("settings.remote.cloudflareToken.missing"))).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: t("appAddresses.enable") }));
  await waitFor(() => expect(enable).toHaveBeenCalledExactlyOnceWith({
    hostname: "laros.example.com", confirmExposure: true, confirmAdoption: false, createName: true, autoNewApps: true,
  }));
});

it.each([true, false])("keeps the reconnect notice and chooses the supported sign-in path (%s)", async (oauthAvailable) => {
  fixtures(true);
  const tunnel = await cloudflareApi.tunnel();
  vi.mocked(cloudflareApi.tunnel).mockResolvedValue({
    ...tunnel, credential: "oauth", accountName: "Home account", reconnectNeeded: true, oauthAvailable,
  });
  render(<RemoteAccessPage />);
  expect(await screen.findByText("Home account")).toBeTruthy();
  expect(screen.getByText("Example tunnel")).toBeTruthy();
  expect(screen.getByText(t("cloudflareConnect.accountCredential"))).toBeTruthy();
  expect(screen.getByText(t("cloudflareConnect.reconnectHint"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t(oauthAvailable ? "cloudflareConnect.signInAgain" : "cloudflareConnect.useKey") }));
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(t("cloudflareConnect.reconnectHint"))).toBeTruthy();
  expect(Boolean(within(dialog).queryByRole("button", { name: t("cloudflareConnect.signInAgain") }))).toBe(oauthAvailable);
  expect(Boolean(within(dialog).queryByLabelText(t("cloudflareConnect.key")))).toBe(!oauthAvailable);
});

it("opens the existing setup from an OAuth callback that already connected the tunnel", async () => {
  const setup = fixtures();
  const tunnel = await cloudflareApi.tunnel();
  const dismiss = vi.fn();
  render(<CloudflareReturnContext value={{
    result: { kind: "connected", tunnel: { ...tunnel, configured: true, tunnelId: "example", apiTokenConfigured: true, credential: "oauth" } },
    dismiss, expire: vi.fn(),
  }}><RemoteAccessPage /></CloudflareReturnContext>);
  await screen.findByRole("textbox", { name: t("appAddresses.name") });
  expect(screen.getAllByRole("dialog")).toHaveLength(1);
  expect(screen.getByRole("dialog", { name: t("appAddresses.setup") })).toBeTruthy();
  expect(setup).toHaveBeenCalledOnce();
  expect(dismiss).toHaveBeenCalledOnce();
});
