// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { sharesApi } from "@/api/shares";
import { shareLinksApi } from "@/api/shareLinks";
import { ShareBadge } from "./ShareBadge";
import { SharedSection } from "./SharedSection";

const share = { id: 7, name: "Family", path: "Media", readOnly: false, guestAccess: false, users: [] };
vi.spyOn(sharesApi, "overview").mockResolvedValue({ shares: [share], status: {} as never });
vi.spyOn(shareLinksApi, "list").mockResolvedValue([
  { id: 1, path: "Media", name: "Media", isFolder: true, createdAt: "", expiresAt: null, maxDownloads: null, downloads: 0, hasPassword: false, active: true },
]);

describe("shared folders", () => {
  it("marks a shared folder with what shares it", async () => {
    render(<ShareBadge path="Media" placement="overlay" />);
    expect(await screen.findByText("Network (Family) · 1 public link")).toBeTruthy();
    const { container } = render(<ShareBadge path="Documents" placement="inline" />);
    expect(container.innerHTML).toBe("");
  });

  it("lists network shares in the sidebar and opens their folder", async () => {
    const onSelect = vi.fn();
    render(<SharedSection location={{ kind: "dir", path: "" }} onSelect={onSelect} iconSize={20} onError={vi.fn()} />);
    fireEvent.click(await screen.findByText("Family"));
    expect(onSelect).toHaveBeenCalledWith({ kind: "dir", path: "Media" });
    expect(screen.getByText("Shared Links")).toBeTruthy();
  });
});
