// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { findApp } from "../registry";
import { openInWindow, openShortcutWindow, resetWebWindows } from "./webWindows";
import { WebPage } from "./WebPage";

const framing = vi.fn();
vi.mock("@/api/apps", () => ({
  appsApi: { framing: (id: string) => framing(id), frame: () => Promise.resolve({ port: null }) },
}));

describe("WebPage", () => {
  afterEach(() => vi.restoreAllMocks());
  beforeEach(() => {
    resetWebWindows();
    framing.mockReset();
  });

  it("frames the page once the server allows it, under the app's own name", async () => {
    framing.mockResolvedValue({ framing: "allowed" });
    openInWindow({ id: "movies", name: "Movies", icon: "/m.png" }, "https://movies.example.test/");
    const manifest = findApp("web:movies");
    expect(manifest).toMatchObject({ title: "Movies", iconSrc: "/m.png" });
    expect(findApp("web:movies")).toBe(manifest);
    render(<WebPage windowId="web:movies" />);
    const frame = await screen.findByTitle("Movies");
    expect(frame.getAttribute("src")).toBe("https://movies.example.test/");
    expect(frame.getAttribute("sandbox")).toContain("allow-scripts");
  });

  it("keeps the frame mounted and remembers a hidden bar when the app reopens", async () => {
    framing.mockResolvedValue({ framing: "allowed" });
    openInWindow({ id: "reader", name: "Reader", icon: null }, "https://reader.test/");
    const Action = findApp("web:reader")?.TitleAction;
    if (!Action) throw new Error("Missing address bar action");
    const content = <><Action /><WebPage windowId="web:reader" /></>;
    const view = render(content);
    const frame = await screen.findByTitle("Reader");
    fireEvent.click(screen.getByRole("button", { name: "Hide address bar" }));
    expect(screen.getByTitle("Reader")).toBe(frame);
    expect(screen.queryByRole("button", { name: "Open in New Tab" })).toBeNull();
    view.unmount();
    render(content);
    fireEvent.click(screen.getByRole("button", { name: "Show address bar" }));
    expect(screen.getByRole("button", { name: "Open in New Tab" })).toBeTruthy();
  });

  it("offers a new tab when the page refuses frames", async () => {
    framing.mockResolvedValue({ framing: "blocked" });
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    openInWindow({ id: "dns", name: "DNS", icon: null }, "http://pi:3000/admin");
    render(<WebPage windowId="web:dns" />);
    expect(await screen.findByText("Open DNS in your browser")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open in Browser Window" }));
    expect(open).toHaveBeenCalledWith("http://pi:3000/admin", "_blank", expect.stringContaining("popup,noopener,noreferrer"));
    fireEvent.click(screen.getByRole("button", { name: "Open in New Tab" }));
    expect(open).toHaveBeenCalledWith("http://pi:3000/admin", "_blank", "noopener,noreferrer");
    expect(screen.queryByTitle("DNS")).toBeNull();
  });

  it("keeps a browser exit available for opaque failures and updates the page after editing", () => {
    openShortcutWindow(7, "Reader", "https://reader.test/one", null);
    render(<WebPage windowId="web:link:7" />);
    const frame = screen.getByTitle("Reader");
    expect(frame.getAttribute("sandbox")).not.toContain("allow-same-origin");
    expect(frame.getAttribute("sandbox")).not.toContain("allow-top-navigation");
    expect(frame.getAttribute("referrerpolicy")).toBe("no-referrer");
    expect(screen.getByRole("button", { name: "Open in Browser Window" })).toBeTruthy();
    expect(framing).not.toHaveBeenCalled();
    act(() => openShortcutWindow(7, "Reader", "https://reader.test/two", null));
    expect(screen.getByTitle("Reader").getAttribute("src")).toBe("https://reader.test/two");
    act(() => resetWebWindows());
    expect(screen.queryByTitle("Reader")).toBeNull();
  });

  it("does not embed the shell in itself", () => {
    openShortcutWindow(1, "Local", location.origin + "/?open=files", null);
    render(<WebPage windowId="web:link:1" />);
    expect(screen.queryByTitle("Local")).toBeNull();
    expect(screen.getByText("Open Local in your browser")).toBeTruthy();
  });

  it("shows nothing for a page window this visit never opened", () => {
    const { container } = render(<WebPage windowId="web:gone" />);
    expect(container.textContent).toBe("");
    expect(findApp("web:gone")).toBeUndefined();
  });
});
