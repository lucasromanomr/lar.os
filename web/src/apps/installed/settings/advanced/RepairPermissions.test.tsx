// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { RepairPermissions, repairText } from "./RepairPermissions";

const api = vi.hoisted(() => ({ repairPermissions: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));

const button = () => screen.getByRole("button", { name: "Repair permissions" }) as HTMLButtonElement;

afterEach(() => vi.clearAllMocks());

describe("repairText", () => {
  it("says what changed, or that nothing had to", () => {
    expect(repairText({ created: 1, fixed: 4 })).toBe("Permissions repaired: 1 folders created, 4 items fixed.");
    expect(repairText({ created: 0, fixed: 0 })).toBe("Permissions are already right. Nothing needed fixing.");
  });
});

describe("RepairPermissions", () => {
  it("repairs the app's folders and reports the result", async () => {
    api.repairPermissions.mockResolvedValue({ created: 0, fixed: 2 });
    render(<RepairPermissions appId="openlist" busy={false} />);
    fireEvent.click(button());
    expect((await screen.findByRole("status")).textContent).toBe("Permissions repaired: 0 folders created, 2 items fixed.");
    expect(api.repairPermissions).toHaveBeenCalledWith("openlist");
  });

  it("shows a failure", async () => {
    api.repairPermissions.mockRejectedValue(new ApiError(500, "internal", "boom"));
    render(<RepairPermissions appId="openlist" busy={false} />);
    fireEvent.click(button());
    expect((await screen.findByRole("alert")).textContent).toBeTruthy();
  });

  it("waits while a job runs for the app", () => {
    render(<RepairPermissions appId="openlist" busy />);
    expect(button().disabled).toBe(true);
  });
});
