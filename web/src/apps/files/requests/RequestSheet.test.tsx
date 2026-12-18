// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fileRequestsApi } from "@/api/fileRequests";
import { DAY, MIB } from "./options";
import { RequestSheet } from "./RequestSheet";

const row = {
  id: 1, folder: "Inbox-f3d7", total: 100 * MIB, perFile: 10 * MIB,
  used: 2 * MIB, received: 1, active: true, expiresAt: 1_999_999_999,
};
afterEach(() => vi.restoreAllMocks());

describe("Private file requests in Files", () => {
  it("creates with finite limits and shows the one-time address and QR code", async () => {
    vi.spyOn(fileRequestsApi, "list").mockResolvedValue([]);
    const create = vi.spyOn(fileRequestsApi, "create").mockResolvedValue({ request: row, urlPath: "/request#example" });
    const open = vi.fn();
    render(<RequestSheet onClose={vi.fn()} onFolder={open} />);
    fireEvent.change(screen.getByLabelText("Maximum per file"), { target: { value: "500" } });
    fireEvent.change(screen.getByLabelText("Total limit"), { target: { value: "100" } });
    fireEvent.click(screen.getByRole("button", { name: "Create upload link" }));
    expect(await screen.findByRole("img", { name: /Scan to send/ })).toBeTruthy();
    expect(create).toHaveBeenCalledWith({ lifetime: 7 * DAY, total: 100 * MIB, perFile: 100 * MIB });
    expect(screen.getByDisplayValue(`${location.origin}/request#example`)).toBeTruthy();
    expect(screen.getByText(/Reopen Request files to revoke/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open folder" }));
    expect(open).toHaveBeenCalledWith(row.folder);
  });

  it("shows usage and revokes only after confirming the affected folder", async () => {
    vi.spyOn(fileRequestsApi, "list").mockResolvedValueOnce([row]).mockResolvedValue([]);
    const revoke = vi.spyOn(fileRequestsApi, "revoke").mockResolvedValue();
    render(<RequestSheet onClose={vi.fn()} onFolder={vi.fn()} />);
    expect(await screen.findByText(row.folder)).toBeTruthy();
    expect(screen.getByText(/2 MB \/ 100 MB/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Revoke" }));
    expect(revoke).not.toHaveBeenCalled();
    expect(screen.getByText(/Revoke the link for Inbox-f3d7/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Revoke" }));
    await waitFor(() => expect(screen.queryByText(row.folder)).toBeNull());
    expect(revoke).toHaveBeenCalledWith(row.id);
  });
});
