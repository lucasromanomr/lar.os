// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { Dependencies } from "./Dependencies";
import { StartupWait } from "./StartupWait";

const api = vi.hoisted(() => ({
  get: vi.fn(), save: vi.fn(), app: vi.fn(), apps: vi.fn(), review: vi.fn(),
}));
vi.mock("@/api/appDependencies", () => ({ dependencyApi: api }));
vi.mock("@/api/apps", () => ({ storeApi: api }));
vi.mock("@/apps/store/openStoreApp", () => ({ openStoreApp: api.review }));
vi.mock("@/lib/appJobs/useAppsOverview", () => ({
  useAppsOverview: () => ({ data: { apps: [
    { id: "web", name: "Website", status: "running" },
    { id: "db", name: "Database", status: "stopped" },
  ] } }),
}));

beforeEach(() => {
  api.get.mockResolvedValue({ links: [], waitingFor: null });
  api.save.mockResolvedValue(undefined);
});
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  vi.useRealTimers();
});

it("requires explicit consent for an installed app and does not offer a self link", async () => {
  render(<Dependencies appId="web" busy={false} />);
  const installed = await screen.findByLabelText("Add an installed app");
  expect(screen.queryByText("Website · web")).toBeNull();
  fireEvent.change(installed, { target: { value: "db" } });
  expect(screen.queryByRole("switch")).toBeNull();
  fireEvent.change(screen.getByLabelText("How does this app use Database?"), { target: { value: "required" } });
  expect(screen.getByText(/Starting this app is blocked/)).toBeTruthy();
  fireEvent.click(screen.getByRole("switch", { name: "Allow LarOS to start Database first" }));
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Dependencies saved")).toBeTruthy();
  expect(api.save).toHaveBeenCalledWith("web", [{ id: "db", required: true, approved: true }]);
});

it("lets a missing optional app open the Store without installing it or granting startup", async () => {
  const item = { name: "Metrics", id: "metrics", runsHere: true };
  api.apps.mockResolvedValue([item]);
  api.app.mockResolvedValue(item);
  render(<Dependencies appId="web" busy={false} />);
  fireEvent.change(await screen.findByRole("searchbox"), { target: { value: "met" } });
  fireEvent.click(await screen.findByRole("button", { name: "Add" }));
  expect(screen.queryByRole("switch")).toBeNull();
  expect(screen.getByText(/Optional apps never block/)).toBeTruthy();
  fireEvent.click(await screen.findByRole("button", { name: "Review Metrics in the Store" }));
  expect(api.review).toHaveBeenCalledWith("metrics");
  expect(api.save).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.save).toHaveBeenCalledWith("web", [{ id: "metrics", required: false, approved: false }]));
});

it("keeps a rejected edit available and explains a cycle in the user's language", async () => {
  api.save.mockRejectedValue(new ApiError(400, "app_dependency_cycle", "server diagnostic"));
  render(<Dependencies appId="web" busy={false} />);
  fireEvent.change(await screen.findByLabelText("Add an installed app"), { target: { value: "db" } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect((await screen.findByRole("alert")).textContent).toContain("would wait for each other");
  expect(screen.getByLabelText("How does this app use Database?")).toBeTruthy();
});

it("names the database during a slow start and ends polling when the operation finishes", async () => {
  vi.useFakeTimers();
  api.get.mockResolvedValue({ links: [], waitingFor: "db" });
  const { unmount } = render(<StartupWait appId="web" />);
  await act(async () => { await vi.advanceTimersByTimeAsync(500); });
  expect(screen.getByRole("status").textContent).toContain("Waiting for db");
  unmount();
  await act(async () => { await vi.advanceTimersByTimeAsync(10000); });
  expect(api.get).toHaveBeenCalledTimes(1);
});
