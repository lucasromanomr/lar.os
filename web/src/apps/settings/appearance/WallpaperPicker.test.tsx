// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { WallpaperPicker } from "./WallpaperPicker";

const chosen: unknown[] = [];
vi.mock("@/shell/common/wallpaperStore", () => ({
  chooseWallpaper: (w: unknown) => (chosen.push(w), Promise.resolve()),
  currentWallpaperImage: () => null,
  uploadWallpaper: () => Promise.resolve(),
  isDark: () => false,
}));

beforeEach(() => vi.useFakeTimers({ toFake: ["Date"] }));
afterEach(() => {
  chosen.length = 0;
  vi.useRealTimers();
});

const tile = (name: string) => screen.getByRole("radio", { name: new RegExp(name) });

describe("WallpaperPicker", () => {
  it("shows each category as a row and picks a wallpaper with one tap", () => {
    render(<WallpaperPicker selected={{ kind: "builtin", id: "default" }} />);
    expect(screen.getByRole("radiogroup", { name: "Landscapes" })).toBeTruthy();
    fireEvent.click(tile("Prism"));
    expect(chosen).toEqual([{ kind: "builtin", id: "prism" }]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens the full-screen preview on a double tap and uses the wallpaper from there", () => {
    render(<WallpaperPicker selected={{ kind: "builtin", id: "default" }} />);
    fireEvent.click(tile("Prism"));
    vi.advanceTimersByTime(200);
    fireEvent.click(tile("Prism"));
    const dialog = screen.getByRole("dialog", { name: "Prism" });
    fireEvent.keyDown(dialog, { key: "ArrowRight" });
    expect(within(screen.getByRole("dialog")).getByRole("heading").textContent).not.toBe("Prism");
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowLeft" });
    fireEvent.click(within(screen.getByRole("dialog", { name: "Prism" })).getByRole("button", { name: "Use this wallpaper" }));
    expect(chosen.at(-1)).toEqual({ kind: "builtin", id: "prism" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("previews from the expand button and says which one is in use", () => {
    render(<WallpaperPicker selected={{ kind: "builtin", id: "prism" }} />);
    fireEvent.click(screen.getByRole("button", { name: "Preview Prism full screen" }));
    const dialog = screen.getByRole("dialog", { name: "Prism" });
    expect(within(dialog).getByText("In use")).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Close preview" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chosen).toEqual([]);
  });
});
