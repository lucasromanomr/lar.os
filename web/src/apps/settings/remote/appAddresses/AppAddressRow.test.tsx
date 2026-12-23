// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { appAddressesApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { useSettingsRequest } from "../../navigation";
import { AppAddressRow } from "./AppAddressRow";
import type { AddressRow } from "./addressPresentation";
import { fixture } from "./testAddressFixture";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

function row(values: Partial<AddressRow> = {}, suffix: string | null = ".example.com") {
  const changed = vi.fn();
  render(<ul><AppAddressRow row={{ ...fixture, ...values }} suffix={suffix} manage onChanged={changed} /></ul>);
  return changed;
}

function trigger() {
  return screen.getByRole("button", { name: t("appAddresses.rows.actions", { app: fixture.name }) });
}

async function menu(user: ReturnType<typeof userEvent.setup>) {
  const button = trigger();
  button.focus();
  await user.keyboard("{Enter}");
  return screen.findByRole("menu");
}

async function edit(user: ReturnType<typeof userEvent.setup>) {
  const items = await menu(user);
  await user.click(within(items).getByRole("menuitem", { name: t("appAddresses.rows.edit") }));
  return screen.findByRole<HTMLInputElement>("textbox", { name: t("appAddresses.rows.name") });
}

it("previews locally, submits by keyboard and restores focus when the dialog closes", async () => {
  const user = userEvent.setup();
  const save = vi.spyOn(appAddressesApi, "setName").mockResolvedValue(undefined);
  const preview = vi.spyOn(appAddressesApi, "preview");
  const changed = row();
  const input = await edit(user);
  const suffix = document.getElementById(input.getAttribute("aria-describedby") ?? "");
  expect(suffix?.textContent).toBe(".example.com");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: t("common.save") }).disabled).toBe(true);
  await user.clear(input);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: t("common.save") }).disabled).toBe(true);
  await user.type(input, "TV");
  const address = screen.getByText(t("appAddresses.rows.preview"));
  expect(address.textContent).toBe(`${t("appAddresses.rows.preview")} https://tv.example.com`);
  expect(address.querySelectorAll("wbr")).toHaveLength(2);
  expect(preview).not.toHaveBeenCalled();
  expect(save).not.toHaveBeenCalled();
  expect(screen.getByText(t("appAddresses.rows.changeWarning"))).toBeTruthy();
  await user.keyboard("{Enter}");
  await waitFor(() => expect(changed).toHaveBeenCalledOnce());
  expect(save).toHaveBeenCalledExactlyOnceWith("notes", { label: "tv" });
  await waitFor(() => expect(document.activeElement).toBe(trigger()));
});

it.each([
  ["app_address_taken", "errors.appAddressTaken"],
  ["app_address_cannot_check", "errors.appAddressCannotCheck"],
  ["app_address_label_invalid", "errors.appAddressLabelInvalid"],
] as const)("keeps the typed name and puts focus next to the %s error", async (code, key) => {
  const user = userEvent.setup();
  vi.spyOn(appAddressesApi, "setName").mockRejectedValue(new ApiError(409, code, "fixture"));
  row({ label: "tv", custom: true, hostname: "tv.example.com" });
  const input = await edit(user);
  await user.clear(input);
  await user.type(input, "new-name");
  await user.click(screen.getByRole("button", { name: t("common.save") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t(key));
  expect(input.value).toBe("new-name");
  expect(input.getAttribute("aria-invalid")).toBe("true");
  expect(document.activeElement).toBe(input);
  await user.keyboard("{Escape}");
  await waitFor(() => expect(document.activeElement).toBe(trigger()));
});

it("offers the automatic name again, and confirms turning off with the same consequence", async () => {
  const user = userEvent.setup();
  const reset = vi.spyOn(appAddressesApi, "resetName").mockResolvedValue(undefined);
  const enabled = vi.spyOn(appAddressesApi, "setEnabled").mockResolvedValue(undefined);
  const changed = row({ label: "tv", custom: true, hostname: "tv.example.com" });
  const input = await edit(user);
  const automatic = screen.getByRole<HTMLButtonElement>("button", { name: t("appAddresses.rows.automatic") });
  const cancel = screen.getByRole("button", { name: t("common.cancel") });
  const save = screen.getByRole<HTMLButtonElement>("button", { name: t("common.save") });
  expect(automatic.closest("form")).toBe(input.form);
  expect(automatic.type).toBe("button");
  expect(save.form).toBe(input.form);
  expect(save.parentElement).toBe(cancel.parentElement);
  expect(save.parentElement?.contains(automatic)).toBe(false);
  await user.click(screen.getByRole("button", { name: t("appAddresses.rows.automatic") }));
  await waitFor(() => expect(reset).toHaveBeenCalledWith("notes"));
  await waitFor(() => expect(document.activeElement).toBe(trigger()));
  await user.click(within(await menu(user)).getByRole("menuitem", { name: t("appAddresses.rows.turnOff") }));
  expect(screen.getByText(t("appAddresses.rows.changeWarning"))).toBeTruthy();
  expect(enabled).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: t("appAddresses.rows.turnOff") }));
  await waitFor(() => expect(changed).toHaveBeenCalledTimes(2));
  expect(enabled).toHaveBeenCalledWith("notes", { enabled: false });
});

it("turns on an off address without opening an edit dialog", async () => {
  const user = userEvent.setup();
  const enabled = vi.spyOn(appAddressesApi, "setEnabled").mockResolvedValue(undefined);
  row({ hostname: null, state: "off", reason: "disabled" });
  await user.click(within(await menu(user)).getByRole("menuitem", { name: t("appAddresses.rows.turnOn") }));
  expect(enabled).toHaveBeenCalledWith("notes", { enabled: true });
});

it.each(["noWebPage", "httpsOnly", "featureOff"] as const)("shows the %s reason with no actions", (reason) => {
  row({ hostname: null, state: reason === "featureOff" ? "off" : reason, reason });
  expect(screen.getByText(t(`appAddresses.rows.state.${reason}`))).toBeTruthy();
  expect(screen.queryByRole("button")).toBeNull();
});

it("shows and copies two Cloudflare names beside an active LarOS address", async () => {
  const user = userEvent.setup();
  const write = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { ...window.navigator, clipboard: { writeText: write } });
  try {
    row({ handMadeHostnames: ["watch.example.com", "movies.example.com"] });
    expect(screen.getByRole("link", { name: fixture.hostname ?? "" }).getAttribute("href")).toBe("https://notes-home.example.com");
    expect(screen.getByRole("link", { name: "watch.example.com" }).getAttribute("href")).toBe("https://watch.example.com");
    expect(screen.getByRole("link", { name: "movies.example.com" }).getAttribute("href")).toBe("https://movies.example.com");
    expect(screen.getAllByText(t("appAddresses.rows.handMade"))).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: t("appAddresses.rows.copyNamed", { hostname: "movies.example.com" }) }));
    expect(write).toHaveBeenCalledWith("https://movies.example.com");
    expect((await screen.findByRole("status")).textContent).toBe(t("appAddresses.rows.copied"));
    const items = within(await menu(user));
    expect(items.getAllByRole("menuitem")).toHaveLength(4);
    await user.click(items.getByRole("menuitem", { name: t("appAddresses.rows.turnOff") }));
    expect(screen.getByText(t("appAddresses.rows.handMadeKeepWorking"), { exact: false })).toBeTruthy();
  } finally {
    vi.unstubAllGlobals();
  }
});

it.each(["disabled", "httpsOnly"] as const)("keeps Cloudflare names open and copyable while the LarOS address is %s", async (reason) => {
  const user = userEvent.setup();
  row({ state: reason === "httpsOnly" ? "httpsOnly" : "off", reason, hostname: null, handMadeHostnames: ["direct.example.com"] });
  expect(screen.getByRole("link", { name: "direct.example.com" }).getAttribute("href")).toBe("https://direct.example.com");
  expect(screen.getByRole("button", { name: t("appAddresses.rows.copyNamed", { hostname: "direct.example.com" }) })).toBeTruthy();
  const actionButton = screen.queryByRole("button", { name: t("appAddresses.rows.actions", { app: fixture.name }) });
  expect(Boolean(actionButton)).toBe(reason === "disabled");
  if (actionButton) await user.click(actionButton);
  expect(Boolean(screen.queryByRole("menuitem", { name: t("appAddresses.rows.turnOn") }))).toBe(reason === "disabled");
});

it("takes the person to public names from a published row", () => {
  function SettingsTarget() {
    return <output>{useSettingsRequest().anchor}</output>;
  }
  row({ state: "published", hostname: "photos.example.com" });
  const address = screen.getByRole("link", { name: "photos.example.com" });
  expect(address.textContent).toBe("photos.example.com");
  expect(address.querySelectorAll("wbr")).toHaveLength(2);
  render(<SettingsTarget />);
  fireEvent.click(screen.getByRole("link", { name: t("settings.remote.publications") }));
  expect(screen.getByText("settings.remote.publications")).toBeTruthy();
  expect(screen.queryByRole("button")).toBeNull();
});

it("offers editing for a conflict and shows when an ignored name uses the automatic address", async () => {
  const user = userEvent.setup();
  row({ state: "off", reason: "conflict", hostname: null });
  expect(screen.getByText(t("appAddresses.rows.state.conflict"))).toBeTruthy();
  expect(await edit(user)).toBeTruthy();
  cleanup();
  row({ label: "home", ignoredLabel: "home" });
  expect(screen.getByText(t("appAddresses.rows.ignored", { name: "home" }))).toBeTruthy();
});

it("does not guess the end of a name when the configured domain is unavailable", () => {
  row({ state: "off", reason: "conflict", hostname: null, automaticHostname: null }, null);
  expect(screen.getByText(t("appAddresses.rows.domainUnavailable"))).toBeTruthy();
  expect(screen.queryByRole("button")).toBeNull();
});
