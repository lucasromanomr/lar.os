// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setCurrentUser } from "@/auth/currentUser";
import { memberSpace } from "@/api/memberSpace";
import { accessGroups } from "@/api/accessGroups";
import { AccessGroups } from "./AccessGroups";
import { MemberSpace } from "./MemberSpace";

vi.mock("@/lib/appJobs/useAppsOverview", () => ({
  useAppsOverview: () => ({ failed: false, data: { apps: [{ id: "music", name: "Music" }] } }),
}));

const ana = { username: "ana", displayName: "Ana", role: "member" as const, id: 2, avatarUpdatedAt: null, createdAt: "" };
const home = { user: 2, username: "ana", bytes: 50, partial: false, sampledAt: 1234567890, limitMib: null };

afterEach(() => {
  vi.restoreAllMocks();
  setCurrentUser(null);
});

describe("Member settings", () => {
  it("saves explicit membership and apps in one change", async () => {
    vi.spyOn(accessGroups, "list").mockResolvedValue([]);
    const save = vi.spyOn(accessGroups, "save").mockImplementation(async (group) => ({ ...group, id: 1, revision: 1 }));
    render(<AccessGroups users={[ana, { ...ana, id: 3, role: "admin", username: "admin" }]} />);
    fireEvent.click(await screen.findByText("New group"));
    fireEvent.change(screen.getByLabelText("Group name"), { target: { value: "Family" } });
    expect(screen.queryByRole("switch", { name: "admin" })).toBeNull();
    fireEvent.click(screen.getByRole("switch", { name: "ana" }));
    fireEvent.click(screen.getByRole("switch", { name: "Music" }));
    fireEvent.click(screen.getByText("Save"));
    expect(await screen.findByRole("status")).toBeTruthy();
    expect(save).toHaveBeenCalledWith({ id: null, revision: 0, name: "Family", apps: ["music"], members: [2] });
  });

  it("never requests other people's measurements for a member", async () => {
    setCurrentUser({ username: "ana", role: "member" });
    const list = vi.spyOn(memberSpace, "list").mockResolvedValue([]);
    vi.spyOn(memberSpace, "mine").mockResolvedValue([{ ...home, partial: true }]);
    render(<MemberSpace />);
    expect(await screen.findByText(/At least/)).toBeTruthy();
    expect(list).not.toHaveBeenCalled();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("accepts only positive whole thresholds and keeps the saved value", async () => {
    vi.spyOn(memberSpace, "list").mockResolvedValue([home]);
    const save = vi.spyOn(memberSpace, "set").mockResolvedValue(undefined);
    render(<MemberSpace />);
    fireEvent.click(await screen.findByText("ana"));
    const field = screen.getByLabelText("Size in MiB");
    fireEvent.change(field, { target: { value: "0" } });
    expect(screen.getByText("Save").closest("button")?.disabled).toBe(true);
    fireEvent.change(field, { target: { value: "2" } });
    fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(save).toHaveBeenCalledWith(2, 2));
    expect(await screen.findByText(/Alert saved/)).toBeTruthy();
  });
});
