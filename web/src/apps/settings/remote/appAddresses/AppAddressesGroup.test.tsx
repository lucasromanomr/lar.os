// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { AppAddressesGroup } from "./AppAddressesGroup";

const chosen = "laros.example.com";
const manual = "home.example.com";
const off: AppAddressesDto = { enabled: false, chosen: null, addresses: [], apps: [], handMadeKnown: true, choices: [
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

it("turns on only after confirming the internet exposure", async () => {
  const enable = vi.spyOn(appAddressesApi, "enable").mockResolvedValue(undefined);
  const { changed } = group();
  fireEvent.click(screen.getByRole("switch"));
  expect(enable).not.toHaveBeenCalled();
  expect(screen.getByText(t("appAddresses.exposure"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.enable") }));
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(enable).toHaveBeenCalledWith({ hostname: chosen, confirmExposure: true, confirmAdoption: false });
});

it("shows the hand-made route, Access and a translated rule error without closing", async () => {
  const enable = vi.spyOn(appAddressesApi, "enable").mockRejectedValue(new ApiError(409, "app_addresses_multiple_connectors", "ignored"));
  group();
  fireEvent.click(screen.getByRole("switch"));
  fireEvent.change(screen.getByRole("combobox"), { target: { value: manual } });
  expect(screen.getByText(t("appAddresses.adopt", { service: "http://192.168.0.2:3000" }))).toBeTruthy();
  expect(screen.getByText(t("appAddresses.access"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.enable") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("errors.appAddressesMultipleConnectors"));
  expect(enable).toHaveBeenCalledWith({ hostname: manual, confirmExposure: true, confirmAdoption: true });
  expect(screen.getByRole<HTMLSelectElement>("combobox").value).toBe(manual);
});

it("shows the automatic addresses and asks before turning them off", async () => {
  const disable = vi.spyOn(appAddressesApi, "disable").mockResolvedValue(undefined);
  const { changed } = group({ ...off, enabled: true, chosen, addresses: [{ appId: "notes", hostname: "notes-laros.example.com" }] });
  expect(screen.getByRole("link", { name: "notes-laros.example.com" }).getAttribute("href")).toBe("https://notes-laros.example.com");
  fireEvent.click(screen.getByRole("switch"));
  expect(disable).not.toHaveBeenCalled();
  expect(screen.getByText(t("appAddresses.disableHint"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("appAddresses.disable") }));
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(disable).toHaveBeenCalledOnce();
});

it("opens the shared setup when there is no LarOS name", () => {
  const { setup } = group({ ...off, choices: [] });
  expect(screen.getByText(t("appAddresses.noName"))).toBeTruthy();
  fireEvent.click(screen.getByRole("switch"));
  expect(setup).toHaveBeenCalledOnce();
});
