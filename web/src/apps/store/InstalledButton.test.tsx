// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppUpdateDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { InstalledButton } from "./InstalledButton";

const api = vi.hoisted(() => ({ update: vi.fn() }));
const noteStarted = vi.hoisted(() => vi.fn());
vi.mock("@/lib/appJobs/appEvents", () => ({ noteStarted, snapshot: () => ({ jobs: new Map() }) }));
const open = vi.hoisted(() => vi.fn());
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));
vi.mock("../installed/openAppSettings", () => ({ openAppSettings: open }));

const app = { id: "hub", name: "Hub", webPort: null, webPath: "/", webScheme: "http" } as AppDto;
const update = (approvalRequired: boolean) => ({ appId: "hub", approvalRequired }) as AppUpdateDto;

afterEach(() => vi.clearAllMocks());

describe("InstalledButton", () => {
  it("offers diagnostics instead of opening a running app with an unavailable page", () => {
    const waiting = { ...app, status: "running" as const, presence: "unavailable" as const, webPort: 5230 };
    render(<InstalledButton app={waiting} update={undefined} size="sm" onStarted={vi.fn()} />);
    expect(screen.queryByRole("button", { name: "Open" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Details" }));
    expect(open).toHaveBeenCalledWith("hub");
  });

  it("starts an update and reports its job", async () => {
    api.update.mockResolvedValue({ jobId: 7, appId: "hub" });
    const onStarted = vi.fn();
    render(<InstalledButton app={app} update={update(false)} size="sm" onStarted={onStarted} />);
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    await waitFor(() => expect(onStarted).toHaveBeenCalledWith(7));
    expect(api.update).toHaveBeenCalledWith("hub");
    expect(noteStarted).toHaveBeenCalledWith(expect.objectContaining({ appId: "hub", kind: "update", phase: "queued", appName: "Hub" }));
  });

  it("announces a refused update and lets the person retry", async () => {
    const onStarted = vi.fn();
    api.update.mockRejectedValueOnce(new Error("Offline")).mockResolvedValueOnce({ jobId: 8, appId: "hub" });
    render(<InstalledButton app={app} update={update(false)} size="sm" onStarted={onStarted} />);
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(await screen.findByRole("alert")).toBeDefined();
    expect(noteStarted).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(onStarted).toHaveBeenCalledWith(8));
  });

  it("opens the app's page when the update asks for new permissions", () => {
    render(<InstalledButton app={app} update={update(true)} size="sm" onStarted={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(open).toHaveBeenCalledWith("hub");
    expect(api.update).not.toHaveBeenCalled();
  });

  it("opens a running app but manages a stopped one on the same web port", () => {
    const web = { ...app, webPort: 8080 };
    const view = render(<InstalledButton app={{ ...web, status: "running" }} update={undefined} size="sm" onStarted={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Open" })).toBeDefined();
    view.rerender(<InstalledButton app={{ ...web, status: "stopped" }} update={undefined} size="sm" onStarted={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Manage" }));
    expect(open).toHaveBeenCalledWith("hub");
  });

  it("opens management for apps without a runnable page", () => {
    render(<InstalledButton app={app} update={undefined} size="sm" onStarted={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Manage" }));
    expect(open).toHaveBeenCalledWith("hub");
  });
});
