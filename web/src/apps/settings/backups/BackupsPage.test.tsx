// @vitest-environment happy-dom
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { backupsMock } from "@/api/mocks/backups";
import { json } from "@/api/mocks/respond";
import { t } from "@/i18n";
import { BackupsPage } from "./BackupsPage";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

/** Serves the page from the `VITE_MOCK` backend and records every change. */
function serveMock(calls: string[]) {
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    if (method !== "GET") calls.push(`${method} ${url}`);
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    return Promise.resolve(backupsMock(method, new URL(url, "http://lar.test"), body) ?? new Response(null, { status: 404 }));
  });
}

const openMenu = (name: string) => fireEvent.keyDown(screen.getByRole("button", { name }), { key: "Enter" });

describe("BackupsPage", () => {
  it("lists plans and starts a backup now", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    expect(await screen.findByText("Diário")).toBeTruthy();
    openMenu(t("settings.backups.more", { name: "Diário" }));
    fireEvent.click(screen.getByRole("menuitem", { name: t("settings.backups.runNow") }));
    await waitFor(() => expect(calls).toContain("POST /api/v1/backups/plans/1/run"));
  });

  it("offers a direct run action in the plan sheet", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    fireEvent.click(await screen.findByText("Diário"));
    const sheet = await screen.findByRole("dialog");
    fireEvent.click(within(sheet).getByRole("button", { name: t("settings.backups.runNow") }));
    await waitFor(() => expect(calls).toContain("POST /api/v1/backups/plans/1/run"));
  });

  it("shows the schedule and the last restore test, and tests now", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    expect(await screen.findByText(/next:/)).toBeTruthy();
    openMenu(t("settings.backups.more", { name: "Diário" }));
    fireEvent.click(screen.getByRole("menuitem", { name: t("settings.backups.testNow") }));
    await waitFor(() => expect(calls).toContain("POST /api/v1/backups/plans/1/test"));
    fireEvent.click(screen.getByText("Diário"));
    const sheet = await screen.findByRole("dialog");
    expect(within(sheet).getByText(t("settings.backups.test.title"))).toBeTruthy();
    expect(within(sheet).getByText(/^Restore verified on/)).toBeTruthy();
  });

  it("shows the last run and restores a copy into a folder after asking", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    fireEvent.click(await screen.findByText("Diário"));
    const sheet = await screen.findByRole("dialog");
    expect(within(sheet).getByText(/left out: \/DATA\/Media/)).toBeTruthy();
    const menus = await within(sheet).findAllByRole("button", { name: t("settings.backups.restore.menu", { name: "jellyfin" }) });
    fireEvent.keyDown(menus[0]!, { key: "Enter" });
    expect(screen.getByRole("menuitem", { name: t("settings.backups.restore.appAction", { name: "jellyfin" }) })).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: t("settings.backups.restore.folderAction") }));
    expect(calls).toEqual([]);
    await act(async () => void fireEvent.click(await screen.findByRole("button", { name: t("settings.backups.restore.confirm") })));
    await waitFor(() => expect(calls).toContain("POST /api/v1/backups/plans/1/snapshots/bb22cc30/restore"));
    expect(await screen.findByText(t("settings.backups.restore.done", { name: "jellyfin" }))).toBeTruthy();
  });

  it("creates a plan after checking the form", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    fireEvent.click(await screen.findByText(t("settings.backups.add")));
    const save = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.backups.form.save") })));
    await save();
    expect(screen.getByText(t("settings.backups.form.passwordShort"))).toBeTruthy();
    const fill = (label: string, value: string) => fireEvent.change(screen.getByLabelText(t(label as never)), { target: { value } });
    fill("settings.backups.form.name", "Nuvem");
    fill("settings.backups.form.folder", "Volumes/Drive/LarOS");
    fill("settings.backups.form.password", "a long secret phrase");
    fill("settings.backups.form.confirm", "a long secret phrase");
    fireEvent.change(screen.getByLabelText(t("settings.backups.form.profile")), { target: { value: "custom" } });
    fireEvent.click(screen.getByRole("switch", { name: t("settings.backups.form.allApps") }));
    await save();
    await waitFor(() => expect(calls).toContain("POST /api/v1/backups/plans"));
    expect(await screen.findByText("Nuvem")).toBeTruthy();
  });

  it("explains profiles and supports monthly and manual schedules", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    fireEvent.click(await screen.findByText(t("settings.backups.add")));
    const profile = screen.getByLabelText(t("settings.backups.form.profile"));
    expect(screen.getByText(t("settings.backups.form.profileHint.system"))).toBeTruthy();
    fireEvent.change(profile, { target: { value: "appSettings" } });
    expect(screen.getByText(t("settings.backups.form.profileHint.appSettings"))).toBeTruthy();
    fireEvent.change(profile, { target: { value: "full" } });
    expect(screen.getByText(t("settings.backups.form.profileHint.full"))).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: t("settings.backups.form.repeat.monthly") }));
    expect(screen.getByLabelText(t("settings.backups.form.dayOfMonth"))).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: t("settings.backups.form.repeat.off") }));
    expect(screen.queryByLabelText(t("settings.backups.form.dayOfMonth"))).toBeNull();
  });

  it("asks before removing a plan", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    await screen.findByText("Nuvem");
    openMenu(t("settings.backups.more", { name: "Nuvem" }));
    fireEvent.click(screen.getByRole("menuitem", { name: t("settings.backups.delete") }));
    const dialog = await screen.findByRole("dialog");
    await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: t("settings.backups.delete") })));
    await waitFor(() => expect(calls).toContain("DELETE /api/v1/backups/plans/2"));
  });

  it("says when restic is missing", async () => {
    setTransport(() => Promise.resolve(json(200, { available: false, busy: false, plans: [], restore: null, testingPlanId: null })));
    render(<BackupsPage />);
    expect(await screen.findByText(t("settings.backups.engineTitle"))).toBeTruthy();
  });

  it("opens an existing repository and prepares settings on the server", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<BackupsPage />);
    fireEvent.click(await screen.findByRole("button", { name: t("settings.backups.recovery.open") }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText(t("settings.backups.form.folder")), { target: { value: "Volumes/Backup/LarOS" } });
    fireEvent.change(within(dialog).getByLabelText(t("settings.backups.form.password")), { target: { value: "a long secret phrase" } });
    fireEvent.submit(within(dialog).getByLabelText(t("settings.backups.form.password")).closest("form")!);
    const copies = await within(dialog).findAllByRole("button", { name: /^LarOS settings/ });
    fireEvent.click(copies[0]!);
    expect(calls).toEqual(["POST /api/v1/backups/recovery/snapshots"]);
    fireEvent.submit(within(dialog).getByText(t("settings.backups.recovery.prepareHint")).closest("form")!);
    expect(await screen.findByText(t("settings.backups.recovery.ready"))).toBeTruthy();
    expect(await screen.findByText(/sudo \/opt\/lar\/bin\/lar recover settings/)).toBeTruthy();
    expect(calls).toEqual([
      "POST /api/v1/backups/recovery/snapshots",
      "POST /api/v1/backups/recovery/snapshots/aa11bb20/restore",
    ]);
  });
});
