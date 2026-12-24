// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { AppAddressSetupDto } from "@/api/generated/AppAddressSetupDto";
import type { AppAddressSetupNameDto } from "@/api/generated/AppAddressSetupNameDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { SetupAppAddresses } from "./SetupAppAddresses";

const name = "laros.example.com";
const zone = "example.com";
const service = "http://192.168.0.2:3000";
const one = (proposal: AppAddressSetupNameDto = { kind: "new", hostname: name }): AppAddressSetupDto => ({
  missingToken: false, missingTunnel: false, zones: [{ zone, supported: true, proposal }],
});
const enter = async () => (await screen.findByRole<HTMLInputElement>("textbox", { name: t("appAddresses.name") }));
const activate = () => fireEvent.click(screen.getByRole("button", { name: t("appAddresses.enable") }));

function setup(data = one()) {
  vi.spyOn(appAddressesApi, "setup").mockResolvedValue(data);
  vi.spyOn(appAddressesApi, "preview").mockResolvedValue([]);
  const enable = vi.spyOn(appAddressesApi, "enable").mockResolvedValue(undefined);
  const onDone = vi.fn();
  const onNotNow = vi.fn();
  render(<SetupAppAddresses onDone={onDone} onNotNow={onNotNow} />);
  return { enable, onDone, onNotNow };
}

afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.useRealTimers(); });

it.each([
  { kind: "new", hostname: name },
  { kind: "published", hostname: name },
  { kind: "handMade", hostname: name, service },
] satisfies AppAddressSetupNameDto[])("offers one $kind proposal before a single mutation", async (proposal) => {
  const { enable, onDone } = setup(one(proposal));
  expect((await enter()).value).toBe(name);
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.getByRole<HTMLInputElement>("switch", { name: t("appAddresses.autoNewApps") }).checked).toBe(true);
  expect(screen.getByText(t("appAddresses.exposure"))).toBeTruthy();
  expect(screen.getByText(t("appAddresses.access")).closest("[hidden]")).toBeTruthy();
  expect(Boolean(screen.queryByText(t("appAddresses.adopt", { service })))).toBe(proposal.kind === "handMade");
  expect(enable).not.toHaveBeenCalled();
  activate();
  await waitFor(() => expect(onDone).toHaveBeenCalledOnce());
  expect(enable).toHaveBeenCalledWith({ hostname: name, confirmExposure: true, confirmAdoption: proposal.kind === "handMade", createName: proposal.kind === "new", autoNewApps: true });
});

it("sends manual mode and labels the preview as examples", async () => {
  const { enable, onDone } = setup();
  vi.mocked(appAddressesApi.preview).mockResolvedValue([{ appId: "notes", hostname: "notes-laros.example.com", sample: true }]);
  const option = await screen.findByRole("switch", { name: t("appAddresses.autoNewApps") });
  fireEvent.click(option);
  expect(await screen.findByText(t("appAddresses.previewExamples"))).toBeTruthy();
  expect(screen.getByText(t("appAddresses.manualAtSetup"))).toBeTruthy();
  expect(screen.getByText(t("appAddresses.exposure"))).toBeTruthy();
  expect(enable).not.toHaveBeenCalled();
  activate();
  await waitFor(() => expect(onDone).toHaveBeenCalledOnce());
  expect(enable).toHaveBeenCalledWith({ hostname: name, confirmExposure: true, confirmAdoption: false, createName: true, autoNewApps: false });
});

it("offers a picker for several domains and makes unsupported domains clear", async () => {
  const data = one();
  const { enable, onNotNow } = setup({ ...data, zones: [...data.zones, { zone: "other.example.com", supported: false, proposal: null }] });
  const picker = await screen.findByRole("combobox", { name: t("appAddresses.zone") });
  fireEvent.change(picker, { target: { value: "other.example.com" } });
  expect(screen.getByRole<HTMLButtonElement>("button", { name: t("appAddresses.enable") }).disabled).toBe(true);
  expect(screen.getByText(t("appAddresses.unsupported"))).toBeTruthy();
  fireEvent.change(picker, { target: { value: zone } });
  expect((await enter()).value).toBe(name);
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.notNow") }));
  expect(onNotNow).toHaveBeenCalledOnce();
  expect(enable).not.toHaveBeenCalled();
});

it("explains the absence of domains and makes no writes", async () => {
  const { enable } = setup({ ...one(), zones: [] });
  expect(await screen.findByText(t("appAddresses.noZones"))).toBeTruthy();
  expect(enable).not.toHaveBeenCalled();
});

it.each([
  ["app_addresses_name_dns_taken", "errors.appAddressesNameDnsTaken"],
  ["app_addresses_name_ingress_taken", "errors.appAddressesNameIngressTaken"],
  ["app_addresses_name_route_taken", "errors.appAddressesNameRouteTaken"],
  ["app_addresses_unsupported_domain", "errors.appAddressesUnsupportedDomain"],
  ["app_addresses_connector_not_running", "errors.appAddressesConnectorNotRunning"],
  ["app_addresses_connector_disconnected", "errors.appAddressesConnectorDisconnected"],
  ["app_addresses_connector_identity_unavailable", "errors.appAddressesConnectorIdentityUnavailable"],
  ["app_addresses_multiple_connectors", "errors.appAddressesMultipleConnectors"],
  ["app_addresses_adoption_dns", "errors.appAddressesAdoptionDns"],
  ["app_addresses_ingress_host_override", "errors.appAddressesIngressHostOverride"],
  ["cloudflare_token_missing", "appAddresses.needsCredentials"],
  ["cloudflare_token_permission", "cloudflareConnect.keyAccess"],
  ["cloudflare_unreachable", "errors.cloudflareUnreachable"],
] as const)("keeps what was typed when the server returns %s", async (code, key) => {
  const { enable, onDone } = setup();
  enable.mockRejectedValue(new ApiError(409, code, "ignored", { host: "typed.example.com" }));
  const input = await enter();
  fireEvent.change(input, { target: { value: "typed.example.com" } });
  activate();
  expect((await screen.findByRole("alert")).textContent).toBe(t(key, { host: "typed.example.com" }));
  expect(input.value).toBe("typed.example.com");
  expect(onDone).not.toHaveBeenCalled();
});

it("debounces edits and ignores a previous preview that arrives after the current preview", async () => {
  setup();
  const input = await enter();
  vi.useFakeTimers();
  type Examples = Awaited<ReturnType<typeof appAddressesApi.preview>>;
  let resolve = (_examples: Examples) => {};
  const pending = new Promise<Examples>((done) => { resolve = done; });
  const preview = vi.mocked(appAddressesApi.preview);
  preview.mockReset().mockReturnValueOnce(pending).mockResolvedValueOnce([{ appId: "notes", hostname: "notes-two.example.com", sample: true }]);
  fireEvent.change(input, { target: { value: "one.example.com" } });
  await act(() => vi.advanceTimersByTimeAsync(300));
  fireEvent.change(input, { target: { value: "partial.example.com" } });
  fireEvent.change(input, { target: { value: "two.example.com" } });
  await act(() => vi.advanceTimersByTimeAsync(299));
  expect(preview).toHaveBeenCalledTimes(1);
  await act(() => vi.advanceTimersByTimeAsync(1));
  expect(preview).toHaveBeenCalledTimes(2);
  expect(preview.mock.calls[0]?.[2]?.aborted).toBe(true);
  await act(async () => resolve([{ appId: "notes", hostname: "notes-one.example.com", sample: true }]));
  const example = within(screen.getByRole("list")).getByRole("listitem");
  expect(example.textContent).toBe("notes-two.example.com");
  expect(example.querySelectorAll("wbr")).toHaveLength(3);
});
