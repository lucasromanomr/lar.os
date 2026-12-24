// @vitest-environment happy-dom
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { AppDto } from "@/api/generated/AppDto";
import { appsApi } from "@/api/apps";
import { appAddressesApi } from "@/api/remoteAccess";
import { setCurrentUser } from "@/auth/currentUser";
import { t } from "@/i18n";
import * as appEvents from "@/lib/appJobs/appEvents";
import { fixture } from "../settings/remote/appAddresses/testAddressFixture";
import { AppAddressDetails } from "./AppAddressDetails";

const app: AppDto = {
  id: "notes", name: "Notes", icon: null, publicHost: null, customIcon: false, customName: false,
  openInWindow: false, webPort: 8080, webPath: "/admin", webScheme: "http", source: { kind: "custom" },
  version: null, installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
};

afterEach(() => { cleanup(); setCurrentUser(null); vi.restoreAllMocks(); });

it("shows only the address available to a member and never loads administrative addresses", async () => {
  setCurrentUser({ role: "member", username: "member" });
  const read = vi.spyOn(appAddressesApi, "read");
  vi.spyOn(appsApi, "address").mockResolvedValue(null);
  const view = render(<AppAddressDetails app={{ ...app, publicHost: "tv.example.com", publicAccess: "automatic" }} />);
  expect(screen.getByRole("link", { name: "tv.example.com" }).getAttribute("href")).toBe("https://tv.example.com/admin");
  await userEvent.setup().click(screen.getByRole("button", { name: t("appAddresses.rows.actions", { app: app.name }) }));
  expect((await screen.findAllByRole("menuitem")).map((item) => item.textContent)).toEqual([
    t("appAddresses.rows.open"), t("appAddresses.rows.copy"),
  ]);
  view.rerender(<AppAddressDetails app={app} />);
  expect(screen.queryByRole("link")).toBeNull();
  expect(read).not.toHaveBeenCalled();
});

it("refreshes the administrative row and notifies the shared open-link inventory after saving", async () => {
  const user = userEvent.setup();
  const notify = vi.spyOn(appEvents, "notifyAppsChanged");
  const read = vi.spyOn(appAddressesApi, "read").mockResolvedValue({
    enabled: true, autoNewApps: true, chosen: "home.example.com", zone: "example.com", choices: [], addresses: [], apps: [{ ...fixture, handMadeHostnames: ["direct.example.com"] }], handMadeKnown: true,
  });
  vi.spyOn(appAddressesApi, "setName").mockImplementation(async () => {
    read.mockResolvedValue({
      enabled: true, autoNewApps: true, chosen: "home.example.com", zone: "example.com", choices: [], addresses: [], handMadeKnown: true,
      apps: [{ ...fixture, label: "tv", hostname: "tv.example.com", custom: true, handMadeHostnames: ["direct.example.com"] }],
    });
  });
  render(<AppAddressDetails app={app} />);
  const actions = await screen.findByRole("button", { name: t("appAddresses.rows.actions", { app: app.name }) });
  await user.click(actions);
  await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: t("appAddresses.rows.edit") }));
  const field = await screen.findByRole("textbox", { name: t("appAddresses.rows.name") });
  await user.clear(field);
  await user.type(field, "tv");
  await user.click(screen.getByRole("button", { name: t("common.save") }));
  await waitFor(() => expect(notify).toHaveBeenCalledOnce());
  expect(await screen.findByRole("link", { name: "tv.example.com" })).toBeTruthy();
  expect(screen.getByRole("link", { name: "direct.example.com" })).toBeTruthy();
  expect(screen.queryByRole("link", { name: fixture.hostname ?? "" })).toBeNull();
  expect(read).toHaveBeenCalledTimes(2);
});


it("offers a direct action for a newly installed app with its address off", async () => {
  const config = {
    enabled: true, autoNewApps: false, chosen: "home.example.com", zone: "example.com",
    choices: [], addresses: [], handMadeKnown: true,
  };
  const read = vi.spyOn(appAddressesApi, "read").mockResolvedValue({
    ...config, apps: [{ ...fixture, state: "off", reason: "disabled", hostname: null }],
  });
  const enable = vi.spyOn(appAddressesApi, "setEnabled").mockImplementation(async () => {
    read.mockResolvedValue({ ...config, apps: [fixture] });
  });
  render(<AppAddressDetails app={app} />);
  const button = await screen.findByRole("button", { name: t("appAddresses.rows.turnOnNamed", { app: app.name }) });
  expect(screen.queryByRole("link")).toBeNull();
  await userEvent.setup().click(button);
  expect(enable).toHaveBeenCalledExactlyOnceWith(app.id, { enabled: true });
  expect(await screen.findByRole("link", { name: "notes-home.example.com" })).toBeTruthy();
});

it("shows the allowed LarOS display address to a member on the local network", async () => {
  setCurrentUser({ role: "member", username: "member" });
  const read = vi.spyOn(appAddressesApi, "read");
  const address = vi.spyOn(appsApi, "address").mockResolvedValue({ hostname: "tv.example.com", published: true });
  render(<AppAddressDetails app={app} />);
  expect((await screen.findByRole("link", { name: "tv.example.com" })).getAttribute("href")).toBe("https://tv.example.com/admin");
  expect(address).toHaveBeenCalledExactlyOnceWith("notes");
  expect(read).not.toHaveBeenCalled();
  expect(screen.queryByRole("link", { name: t("settings.remote.publications") })).toBeNull();
});

it("shows the full Cloudflare notice with the app's address when the names could not be checked", async () => {
  vi.spyOn(appAddressesApi, "read").mockResolvedValue({
    enabled: true, autoNewApps: true, chosen: "home.example.com", zone: "example.com", choices: [], addresses: [],
    apps: [fixture], handMadeKnown: false,
  });
  render(<AppAddressDetails app={app} />);
  const notice = await screen.findByText(t("appAddresses.rows.handMadeUnknown"));
  expect(notice.closest("li")).toBeTruthy();
  expect(screen.getByRole("link", { name: "notes-home.example.com" })).toBeTruthy();
});
