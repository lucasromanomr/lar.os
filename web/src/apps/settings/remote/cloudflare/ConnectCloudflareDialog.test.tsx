// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { awaitingCloudflareResponse } from "./captureCloudflareReturn";
import { ConnectCloudflareDialog } from "./ConnectCloudflareDialog";

const empty: TunnelDto = { configured: false, tunnelId: null, tunnelName: null, accountName: null, connector: "absent",
  apiTokenConfigured: false, credential: "none", reconnectNeeded: false, oauthAvailable: false, connections: null, createdByLaros: false };
const connected: TunnelDto = { ...empty, configured: true, tunnelId: "example", connector: "running", apiTokenConfigured: true, credential: "apiKey" };

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

function draw(options: Partial<Parameters<typeof ConnectCloudflareDialog>[0]> = {}) {
  const props = { initial: null, tunnel: empty, onClose: vi.fn(), onDone: vi.fn(), onExpired: vi.fn(), ...options };
  render(<ConnectCloudflareDialog {...props} />);
  return props;
}

function paste(label: "key" | "paste", value: string) {
  fireEvent.change(screen.getByLabelText(t(`cloudflareConnect.${label}`), { selector: label === "key" ? "input" : "textarea" }), { target: { value } });
}

it("makes the key the only sign-in option and focuses each new choice before pressing it", async () => {
  const connect = vi.spyOn(cloudflareApi, "connect")
    .mockResolvedValueOnce({ kind: "chooseAccount", accounts: [{ id: "one", name: "Home account" }, { id: "two", name: "Work account" }] })
    .mockResolvedValueOnce({ kind: "chooseTunnel", tunnels: [
      { id: "existing", name: "Existing", hostnames: ["home.example.com"], managedLocally: false, connectorRunning: true },
      { id: "local", name: "Local", hostnames: ["other.example.com"], managedLocally: true, connectorRunning: false },
    ] })
    .mockResolvedValueOnce({ kind: "connected", tunnel: connected });
  const { onDone } = draw();
  const user = userEvent.setup();
  expect(screen.queryByRole("button", { name: t("cloudflareConnect.signIn") })).toBeNull();
  expect(screen.getByRole("link", { name: t("cloudflareConnect.createKey") }).getAttribute("href")).toContain("permissionGroupKeys=");
  expect(screen.getByText(t("cloudflareConnect.keyPermission"))).toBeTruthy();
  paste("key", "example-key");
  await user.click(screen.getByRole("button", { name: t("cloudflareConnect.continue") }));
  const accounts = await screen.findByRole("heading", { name: t("cloudflareConnect.chooseAccount") });
  expect(document.activeElement).toBe(accounts);
  expect(screen.queryByLabelText(t("cloudflareConnect.key"))).toBeNull();
  await user.tab();
  expect(document.activeElement?.textContent).toBe(t("cloudflareConnect.choose"));
  await user.keyboard("{Enter}");

  const tunnels = await screen.findByRole("heading", { name: t("cloudflareConnect.chooseTunnel") });
  expect(document.activeElement).toBe(tunnels);
  expect(screen.getByText("home.example.com")).toBeTruthy();
  expect(screen.getByText(t("cloudflareConnect.reuseExposure"))).toBeTruthy();
  expect(screen.getByText(t("cloudflareConnect.connectorElsewhere"))).toBeTruthy();
  expect(screen.getByText(t("cloudflareConnect.localConfig"))).toBeTruthy();
  expect(screen.getByRole<HTMLButtonElement>("button", { name: t("cloudflareConnect.useNamed", { name: "Local" }) }).disabled).toBe(true);
  expect(connect.mock.calls).toEqual([[{ apiToken: "example-key" }], [{ accountId: "one" }]]);
  await user.tab();
  await user.keyboard("{Enter}");
  await waitFor(() => expect(onDone).toHaveBeenCalledWith(connected));
  expect(connect).toHaveBeenLastCalledWith({ accountId: "one", choice: { kind: "use", tunnelId: "existing" } });
});

it("creates another tunnel only when requested and describes when it becomes reachable", async () => {
  const connect = vi.spyOn(cloudflareApi, "connect").mockResolvedValue({ kind: "connected", tunnel: connected });
  draw({ initial: { kind: "chooseTunnel", tunnels: [] } });
  expect(screen.getByText(t("cloudflareConnect.createHint"))).toBeTruthy();
  expect(connect).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.createAnother") }));
  expect(connect).toHaveBeenCalledWith({ choice: { kind: "create" } });
});

it.each(["cloudflare_tunnel_permission", "cloudflare_no_active_zone"] as const)("shows the translated %s error", async (code) => {
  vi.spyOn(cloudflareApi, "connect").mockRejectedValue(new ApiError(400, code, "raw provider message"));
  draw();
  paste("key", "example-key");
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.continue") }));
  const key = code === "cloudflare_tunnel_permission" ? "cloudflareConnect.tunnelKeyPermission" : "errors.cloudflareNoActiveZone";
  expect((await screen.findByRole("alert")).textContent).toBe(t(key));
});

it("opens HTTPS sign-in in the same tab and displays the paste step for the return", async () => {
  const start = vi.spyOn(cloudflareApi, "startOAuth").mockResolvedValue({ authorizationUrl: "https://example.com/" });
  const assign = vi.spyOn(window.location, "assign").mockImplementation(() => {});
  draw({ tunnel: { ...empty, oauthAvailable: true } });
  expect(screen.queryByLabelText(t("cloudflareConnect.key"))).toBeNull();
  expect(screen.getByText(t("cloudflareConnect.signInHint"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.signIn") }));
  await screen.findByRole("textbox", { name: t("cloudflareConnect.paste") });
  expect(start).toHaveBeenCalledWith({ returnTo: window.location.origin });
  expect(assign).toHaveBeenCalledWith("https://example.com/");
  expect(awaitingCloudflareResponse()).toBe(true);
  expect(screen.getByText(t("cloudflareConnect.pasteHint"))).toBeTruthy();
});

it("blocks a non-HTTPS sign-in response and keeps the alternate key path", async () => {
  vi.spyOn(cloudflareApi, "startOAuth").mockResolvedValue({ authorizationUrl: "http://example.com/" });
  const assign = vi.spyOn(window.location, "assign").mockImplementation(() => {});
  draw({ tunnel: { ...empty, oauthAvailable: true } });
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.signIn") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("cloudflareConnect.invalidDestination"));
  expect(assign).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.useKey") }));
  expect(screen.getByLabelText(t("cloudflareConnect.key"))).toBeTruthy();
});

it("clears a submitted response and displays cancellation without an alert", async () => {
  const finish = vi.spyOn(cloudflareApi, "finishOAuth").mockRejectedValue(new ApiError(400, "cloudflare_oauth_denied", "ignored"));
  draw({ initial: { kind: "paste" }, tunnel: { ...empty, oauthAvailable: true } });
  paste("paste", "error=access_denied&state=example-state");
  const response = screen.getByRole<HTMLTextAreaElement>("textbox", { name: t("cloudflareConnect.paste") });
  const submit = screen.getByRole<HTMLButtonElement>("button", { name: t("cloudflareConnect.submitResponse") });
  expect(submit.type).toBe("submit");
  expect(submit.getAttribute("form")).toBe(response.form?.id);
  expect(response.form?.contains(submit)).toBe(false);
  expect(submit.parentElement?.contains(screen.getByRole("button", { name: t("common.cancel") }))).toBe(true);
  expect(submit.parentElement?.contains(screen.getByRole("button", { name: t("cloudflareConnect.signIn") }))).toBe(false);
  response.focus();
  await userEvent.setup().keyboard("{Enter}");
  expect((await screen.findByText(t("cloudflareConnect.cancelled"))).getAttribute("role")).toBe("status");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(finish).toHaveBeenCalledExactlyOnceWith({ state: "example-state", error: "access_denied" });
});

it("ignores Escape during a request and closes on Escape when idle", async () => {
  let resolve: (value: Awaited<ReturnType<typeof cloudflareApi.connect>>) => void = () => {};
  vi.spyOn(cloudflareApi, "connect").mockReturnValue(new Promise((done) => { resolve = done; }));
  const { onClose } = draw();
  const user = userEvent.setup();
  paste("key", "example-key");
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: t("cloudflareConnect.continue") }));
  await user.keyboard("{Escape}");
  expect(onClose).not.toHaveBeenCalled();
  resolve({ kind: "chooseAccount", accounts: [] });
  await screen.findByRole("heading", { name: t("cloudflareConnect.chooseAccount") });
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledOnce();
});

it("submits the key with Enter through the footer and keeps using key wording after an account choice", async () => {
  const connect = vi.spyOn(cloudflareApi, "connect")
    .mockResolvedValueOnce({ kind: "chooseAccount", accounts: [{ id: "home", name: "Home account" }] })
    .mockRejectedValueOnce(new ApiError(400, "cloudflare_tunnel_permission", "ignored"));
  draw({ tunnel: { ...empty, oauthAvailable: true, credential: "oauth", apiTokenConfigured: true } });
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.useKey") }));
  paste("key", "example-key");
  const field = screen.getByLabelText<HTMLInputElement>(t("cloudflareConnect.key"));
  const submit = screen.getByRole<HTMLButtonElement>("button", { name: t("cloudflareConnect.continue") });
  expect(submit.getAttribute("form")).toBe(field.form?.id);
  expect(field.form?.contains(submit)).toBe(false);
  expect(submit.parentElement?.contains(screen.getByRole("button", { name: t("common.cancel") }))).toBe(true);
  field.focus();
  await userEvent.setup().keyboard("{Enter}");
  fireEvent.click(await screen.findByRole("button", { name: t("cloudflareConnect.chooseNamed", { name: "Home account" }) }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("cloudflareConnect.tunnelKeyPermission"));
  expect(connect.mock.calls).toEqual([[{ apiToken: "example-key" }], [{ accountId: "home" }]]);
});

it("uses account wording for an OAuth response even when a key was saved", async () => {
  vi.spyOn(cloudflareApi, "finishOAuth").mockRejectedValue(new ApiError(400, "cloudflare_token_refused", "ignored"));
  draw({ initial: { kind: "paste" }, tunnel: { ...empty, oauthAvailable: true, credential: "apiKey", apiTokenConfigured: true } });
  paste("paste", "code=example-code&state=example-state");
  fireEvent.click(screen.getByRole("button", { name: t("cloudflareConnect.submitResponse") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("cloudflareConnect.accountAccess"));
});
