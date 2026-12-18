// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { storeApi, type StoreAppDto } from "@/api/apps";
import { setCurrentUser } from "@/auth/currentUser";
import { t } from "@/i18n";
import { AppDetail } from "./AppDetail";
import { SavedApps } from "./SavedApps";
import { SavedPage } from "./SavedPage";

vi.mock("@/lib/appJobs/useAppsOverview", () => ({ useAppsOverview: () => ({ data: { dockerAvailable: true } }) }));
vi.mock("@/lib/appJobs/useAppEvents", () => ({ useAppJob: () => undefined }));
vi.mock(import("@/lib/serverUrl/serverAddresses"), async (original) => ({ ...await original(), useServerAddresses: () => ({ server: null, gateway: null }) }));

const app: StoreAppDto = {
  id: "books-reader", name: "Reader", storeId: "books", category: "", developer: "Publisher",
  tagline: "Your books", version: "1.2.3", thumbnail: null, icon: "", webPort: 4533,
  updatedAt: null, architectures: ["arm64"], runsHere: true, systemAccess: false, description: "Read books",
  screenshots: [], author: "Editor", releaseNotes: "", mainService: "reader", webPath: "/", compose: "private",
};
const ref = { id: app.id, storeId: app.storeId };
const page = () => <SavedApps><SavedPage onOpenApp={vi.fn()} onNavigate={vi.fn()} /></SavedApps>;
const detail = () => <SavedApps><AppDetail id={app.id} onOpenApp={vi.fn()} /></SavedApps>;
const key = "lar.store.saved.v1:ana";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
  setCurrentUser(null);
});

it("saves only recipe identifiers, restores a community app and keeps accounts separate", async () => {
  setCurrentUser({ username: "ana", role: "admin" });
  vi.spyOn(storeApi, "app").mockResolvedValue(app);
  const list = vi.spyOn(storeApi, "apps").mockResolvedValue([app, { ...app, name: "Different", id: "other" }]);
  const ui = render(detail());
  fireEvent.click(await screen.findByRole("button", { name: t("apps.store.saved.add") }));
  expect(screen.getByRole("button", { name: t("apps.store.saved.on") }).getAttribute("aria-pressed")).toBe("true");
  expect(JSON.parse(localStorage.getItem(key) ?? "null")).toEqual([ref]);
  ui.unmount();
  const reopened = render(page());
  expect(await screen.findByText(app.name)).toBeTruthy();
  expect(screen.queryByText("Different")).toBeNull();
  expect(list).toHaveBeenCalledWith({ arch: "all" });
  setCurrentUser({ username: "alex", role: "admin" });
  reopened.rerender(page());
  expect(screen.getByText(t("apps.store.saved.empty"))).toBeTruthy();
  expect(list).toHaveBeenCalledTimes(1);
  setCurrentUser({ username: "ana", role: "admin" });
  reopened.rerender(detail());
  fireEvent.click(await screen.findByRole("button", { name: t("apps.store.saved.on") }));
  expect(localStorage.getItem(key)).toBeNull();
});

it("handles damaged storage, picks up changes in another tab and never substitutes another source", async () => {
  setCurrentUser({ username: "ana", role: "admin" });
  localStorage.setItem(key, "bad");
  vi.spyOn(storeApi, "apps").mockResolvedValue([{ ...app, storeId: "other" }]);
  render(page());
  expect(screen.getByText(t("apps.store.saved.empty"))).toBeTruthy();
  localStorage.setItem(key, JSON.stringify([null, ref, ref]));
  act(() => window.dispatchEvent(new StorageEvent("storage", { key })));
  expect(await screen.findByText(t("apps.store.saved.unavailable"))).toBeTruthy();
  expect(screen.queryByText(app.name)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: t("apps.store.saved.removeNamed", { name: app.id }) }));
  expect(screen.getByText(t("apps.store.saved.empty"))).toBeTruthy();
});

it("provides feedback and keeps changes in the open Store if storage is disabled", async () => {
  vi.stubGlobal("localStorage", undefined);
  vi.spyOn(storeApi, "app").mockResolvedValue(app);
  vi.spyOn(storeApi, "apps").mockResolvedValue([app]);
  const ui = render(detail());
  fireEvent.click(await screen.findByRole("button", { name: t("apps.store.saved.add") }));
  expect(screen.getByText(t("apps.store.saved.temporary"))).toBeTruthy();
  ui.rerender(page());
  expect(await screen.findByText(app.name)).toBeTruthy();
});
