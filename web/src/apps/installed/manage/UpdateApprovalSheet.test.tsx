// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppUpdateDto, PermissionsDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { UpdateApprovalSheet } from "./UpdateApprovalSheet";

const api = vi.hoisted(() => ({ update: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));

const permissions: PermissionsDto = {
  hostNetwork: true,
  privileged: false,
  hostProcesses: false,
  dockerSocket: false,
  devices: [],
  capabilities: [],
  sharedFolders: [],
  systemPaths: [],
  securityOptions: [],
  elevated: true,
};
const update: AppUpdateDto = { appId: "hub", currentVersion: "1", storeVersion: "2", newerImages: [], services: [], permissions, approvalRequired: true };
const app = { id: "hub", name: "Hub" } as AppDto;

afterEach(() => vi.clearAllMocks());

describe("UpdateApprovalSheet", () => {
  it("lists the permissions and updates only once they are allowed", async () => {
    api.update.mockResolvedValue({ jobId: 3, appId: "hub" });
    const onOpenChange = vi.fn();
    render(<UpdateApprovalSheet app={app} update={update} open onOpenChange={onOpenChange} />);
    expect(screen.getByText("Shares the server's network directly")).toBeTruthy();
    const confirm = screen.getByRole("button", { name: "Update" }) as HTMLButtonElement;
    expect(confirm.disabled).toBe(true);
    fireEvent.click(screen.getByRole("switch", { name: "Allow these permissions" }));
    fireEvent.click(confirm);
    await waitFor(() => expect(onOpenChange).toHaveBeenCalledWith(false));
    expect(api.update).toHaveBeenCalledWith("hub", permissions);
  });
});
