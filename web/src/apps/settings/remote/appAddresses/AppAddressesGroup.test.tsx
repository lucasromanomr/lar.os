// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import userEvent from "@testing-library/user-event";
import { fixture } from "./testAddressFixture";
import { AppAddressesGroup } from "./AppAddressesGroup";

const chosen = "laros.example.com";
const manual = "home.example.com";
const off: AppAddressesDto = { enabled: false, autoNewApps: true, chosen: null, zone: null, addresses: [], apps: [], handMadeKnown: true, choices: [
  { hostname: chosen, handMade: false, service: null },
  { hostname: manual, handMade: true, service: "http://192.168.0.2:3000" },
] };

function group(value: AppAddressesDto = off) {
  const setup = vi.fn();
  const changed = vi.fn();
  render(<AppAddressesGroup ready onSetup={setup} onChanged={changed}
    state={{ data: { value, error: null }, failed: false, reload: vi.fn(), set: vi.fn() }} />);
  return { setup, changed };
}

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it.each([true, false])("activates with automatic creation set to %s after confirmation", async (autoNewApps) => {
  const enable = vi.spyOn(appAddressesApi, "enable").mockResolvedValue(undefined);
  const { changed } = group();
  expect(screen.queryByRole("switch", { name: t("appAddresses.autoNewApps") })).toBeNull();
  fireEvent.click(screen.getByRole("switch", { name: t("appAddresses.switch") }));
  const option = within(screen.getByRole("dialog")).getByRole<HTMLInputElement>("switch", { name: t("appAddresses.autoNewApps") });
  expect(option.checked).toBe(true);
  if (!autoNewApps) fireEvent.click(option);
  expect(screen.getByText(t(autoNewApps ? "appAddresses.autoAtSetup" : "appAddresses.manualAtSetup"))).toBeTruthy();
  expect(enable).not.toHaveBeenCalled();
  expect(screen.getByText(t("appAddresses.exposure"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.enable") }));
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(enable).toHaveBeenCalledWith({ hostname: chosen, confirmExposure: true, confirmAdoption: false, autoNewApps });
});

it("shows the hand-made route, Access and a translated rule error without closing", async () => {
  const enable = vi.spyOn(appAddressesApi, "enable").mockRejectedValue(new ApiError(409, "app_addresses_multiple_connectors", "ignored"));
  group();
  fireEvent.click(screen.getByRole("switch", { name: t("appAddresses.switch") }));
  fireEvent.change(screen.getByRole("combobox"), { target: { value: manual } });
  expect(screen.getByText(t("appAddresses.adopt", { service: "http://192.168.0.2:3000" }))).toBeTruthy();
  const dialog = within(screen.getByRole("dialog"));
  const disclosure = dialog.getByRole("button", { name: t("appAddresses.learnMore") });
  expect(disclosure.getAttribute("aria-expanded")).toBe("false");
  expect(dialog.getByText(t("appAddresses.access")).closest("[hidden]")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.enable") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("errors.appAddressesMultipleConnectors"));
  expect(enable).toHaveBeenCalledWith({ hostname: manual, confirmExposure: true, confirmAdoption: true, autoNewApps: true });
  expect(screen.getByRole<HTMLSelectElement>("combobox").value).toBe(manual);
});

it("sets the future install option and leaves the off app available to turn on", async () => {
  const change = vi.spyOn(appAddressesApi, "setAutoNewApps").mockResolvedValue(undefined);
  const enable = vi.spyOn(appAddressesApi, "enable");
  const edit = vi.spyOn(appAddressesApi, "setEnabled");
  const { changed } = group({ ...off, enabled: true, chosen, zone: "example.com", autoNewApps: false,
    apps: [{ ...fixture, state: "off", reason: "disabled", hostname: null }] });
  const option = screen.getByRole<HTMLInputElement>("switch", { name: t("appAddresses.autoNewApps") });
  expect(option.checked).toBe(false);
  expect(screen.getByText(t("appAddresses.autoNewAppsHint"))).toBeTruthy();
  fireEvent.click(option);
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(change).toHaveBeenCalledExactlyOnceWith({ enabled: true });
  expect(enable).not.toHaveBeenCalled();
  expect(edit).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: t("appAddresses.rows.turnOnNamed", { app: fixture.name }) })).toBeTruthy();
});

it("shows the error when the install option cannot be saved", async () => {
  vi.spyOn(appAddressesApi, "setAutoNewApps").mockRejectedValue(new ApiError(409, "app_address_feature_off", "ignored"));
  const { changed } = group({ ...off, enabled: true, chosen });
  fireEvent.click(screen.getByRole("switch", { name: t("appAddresses.autoNewApps") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("errors.appAddressFeatureOff"));
  expect(changed).not.toHaveBeenCalled();
});

it("shows the automatic addresses and asks before turning them off", async () => {
  const disable = vi.spyOn(appAddressesApi, "disable").mockResolvedValue(undefined);
  const { changed } = group({ ...off, enabled: true, chosen, zone: "example.com", apps: [{ appId: "notes", name: "Notes", icon: null, state: "active", hostname: "notes-laros.example.com", custom: false,
    label: null, automaticHostname: "notes-laros.example.com", reason: null, ignoredLabel: null, handMadeHostnames: [] }] });
  expect(screen.getByRole("link", { name: "notes-laros.example.com" }).getAttribute("href")).toBe("https://notes-laros.example.com");
  fireEvent.click(screen.getByRole("switch", { name: t("appAddresses.switch") }));
  expect(disable).not.toHaveBeenCalled();
  expect(screen.getByText(t("appAddresses.disableHint"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.disable") }));
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(disable).toHaveBeenCalledOnce();
});

it("opens the shared setup when there is no LarOS name", () => {
  const { setup } = group({ ...off, choices: [] });
  expect(screen.getByText(t("appAddresses.noName"))).toBeTruthy();
  fireEvent.click(screen.getByRole("switch", { name: t("appAddresses.switch") }));
  expect(setup).toHaveBeenCalledOnce();
});

it("shows the empty list and a single quiet notice when manual names cannot be checked", () => {
  group({ ...off, enabled: true, chosen, zone: "example.com", handMadeKnown: false });
  expect(screen.getByText(t("appAddresses.rows.empty"))).toBeTruthy();
  expect(screen.getAllByText(t("appAddresses.rows.handMadeUnknown"))).toHaveLength(1);
});

it("shows progress while loading and lets the person retry a failed read", () => {
  const reload = vi.fn();
  const actions = { ready: true, onSetup: vi.fn(), onChanged: vi.fn() };
  const view = render(<AppAddressesGroup {...actions} state={{ data: null, failed: false, reload, set: vi.fn() }} />);
  expect(screen.getByRole("status").textContent).toBe(t("appAddresses.loading"));
  view.rerender(<AppAddressesGroup {...actions} state={{ data: { value: null, error: "Could not load addresses" }, failed: false, reload, set: vi.fn() }} />);
  expect(screen.getByRole("alert").textContent).toBe("Could not load addresses");
  fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
  expect(reload).toHaveBeenCalledOnce();
});


it("opens the name editor even when no managed address reveals the configured domain", async () => {
  const user = userEvent.setup();
  group({
    ...off, enabled: true, chosen: "home.example.com", zone: "home.example.com",
    apps: [{ ...fixture, automaticHostname: null, hostname: null, state: "off", reason: "conflict" }],
  });
  await user.click(screen.getByRole("button", { name: t("appAddresses.rows.actions", { app: fixture.name }) }));
  await user.click(screen.getByRole("menuitem", { name: t("appAddresses.rows.edit") }));
  const input = await screen.findByRole("textbox", { name: t("appAddresses.rows.name") });
  await user.type(input, "tv");
  expect(screen.getByText(t("appAddresses.rows.preview")).textContent)
    .toBe(`${t("appAddresses.rows.preview")} https://tv.home.example.com`);
});
