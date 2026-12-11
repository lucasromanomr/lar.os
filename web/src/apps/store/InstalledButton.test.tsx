// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppUpdateDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { InstalledButton } from "./InstalledButton";

const api = vi.hoisted(() => ({ update: vi.fn() }));
const open = vi.hoisted(() => vi.fn());
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));
vi.mock("../installed/openAppSettings", () => ({ openAppSettings: open }));

const app = { id: "hub", name: "Hub", webPort: null, webPath: "/", webScheme: "http" } as AppDto;
const update = (approvalRequired: boolean) => ({ appId: "hub", approvalRequired }) as AppUpdateDto;

afterEach(() => vi.clearAllMocks());

describe("InstalledButton", () => {
  it("starts an update and reports its job", async () => {
    api.update.mockResolvedValue({ jobId: 7, appId: "hub" });
    const onStarted = vi.fn();
    render(<InstalledButton app={app} update={update(false)} size="sm" onStarted={onStarted} />);
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    await waitFor(() => expect(onStarted).toHaveBeenCalledWith(7));
    expect(api.update).toHaveBeenCalledWith("hub");
  });

  it("opens the app's page when the update asks for new permissions", () => {
    render(<InstalledButton app={app} update={update(true)} size="sm" onStarted={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    expect(open).toHaveBeenCalledWith("hub");
    expect(api.update).not.toHaveBeenCalled();
  });

  it("offers Open without an update", () => {
    render(<InstalledButton app={app} update={undefined} size="sm" onStarted={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Open" })).toBeTruthy();
  });
});
