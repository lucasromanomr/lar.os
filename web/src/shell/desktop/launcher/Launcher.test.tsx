// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Link } from "@/api/links";
import { openAppPage } from "@/lib/appMenu";
import type { AppIconEntry } from "../../common/presence/useAppIcons";
import { Launcher } from "./Launcher";

const icons = vi.hoisted(() => ({ list: [] as AppIconEntry[] | null }));
vi.mock("../../common/presence/useAppIcons", async (real) => ({
  ...(await real<object>()),
  useAppIcons: () => icons.list,
}));
const links = vi.hoisted(() => ({ list: [] as Link[] }));
vi.mock("../../common/links/linksStore", () => ({ useLinks: () => ({ links: links.list, loaded: true }) }));
vi.mock("@/lib/appMenu", async (real) => ({ ...(await real<object>()), openAppPage: vi.fn() }));

const installed = (id: string, name: string): AppIconEntry => ({
  appId: id,
  app: { id, name, icon: null, presence: "running", progress: null } as AppIconEntry["app"],
  live: null,
});

afterEach(() => {
  vi.restoreAllMocks();
  icons.list = [];
  links.list = [];
});

describe("Launcher", () => {
  it("lists system apps, every installed app and the links, and opens each its own way", () => {
    icons.list = [installed("jellyfin", "Jellyfin"), installed("adguard", "AdGuard Home")];
    links.list = [{ id: 7, title: "Router", url: "http://192.168.8.1", icon: "glyph", iconUrl: null, createdAt: "2026-12-11T00:00:00Z" } as Link];
    const onOpen = vi.fn();
    const onClose = vi.fn();
    const tab = vi.spyOn(window, "open").mockReturnValue(null);
    render(<Launcher onOpen={onOpen} onClose={onClose} />);
    const grid = within(screen.getByRole("list"));
    const names = grid.getAllByRole("button").map((button) => button.textContent);
    expect(names).toContain("Settings");
    expect(names.slice(-3)).toEqual(["AdGuard Home", "Jellyfin", "Router"]);

    fireEvent.click(grid.getByRole("button", { name: "Settings" }));
    expect(onOpen).toHaveBeenCalledWith("settings");
    fireEvent.click(grid.getByRole("button", { name: "Jellyfin" }));
    expect(openAppPage).toHaveBeenCalledWith(expect.objectContaining({ id: "jellyfin" }));
    fireEvent.click(grid.getByRole("button", { name: "Router" }));
    expect(tab).toHaveBeenCalledWith(expect.stringContaining("192.168.8.1"), "_blank", "noopener,noreferrer");
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("finds installed apps by name", () => {
    icons.list = [installed("jellyfin", "Jellyfin")];
    render(<Launcher onOpen={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "jelly" } });
    expect(within(screen.getByRole("list")).getAllByRole("button").map((b) => b.textContent)).toEqual(["Jellyfin"]);
  });
});
