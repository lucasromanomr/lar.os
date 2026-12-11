// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { findApp } from "../registry";
import { openInWindow, resetWebWindows } from "./webWindows";
import { WebPage } from "./WebPage";

const framing = vi.fn();
vi.mock("@/api/apps", () => ({
  appsApi: { framing: (id: string) => framing(id), frame: () => Promise.resolve({ port: null }) },
}));

describe("WebPage", () => {
  beforeEach(() => {
    resetWebWindows();
    framing.mockReset();
  });

  it("frames the page once the server allows it, under the app's own name", async () => {
    framing.mockResolvedValue({ framing: "allowed" });
    openInWindow({ id: "movies", name: "Movies", icon: "/m.png" }, "about:blank");
    const manifest = findApp("web:movies");
    expect(manifest).toMatchObject({ title: "Movies", iconSrc: "/m.png" });
    expect(findApp("web:movies")).toBe(manifest);
    render(<WebPage windowId="web:movies" />);
    const frame = await screen.findByTitle("Movies");
    expect(frame.getAttribute("src")).toBe("about:blank");
    expect(frame.getAttribute("sandbox")).toContain("allow-scripts");
  });

  it("offers a new tab when the page refuses frames", async () => {
    framing.mockResolvedValue({ framing: "blocked" });
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    openInWindow({ id: "dns", name: "DNS", icon: null }, "http://pi:3000/admin");
    render(<WebPage windowId="web:dns" />);
    fireEvent.click(await screen.findByRole("button", { name: "Open in New Tab" }));
    expect(open).toHaveBeenCalledWith("http://pi:3000/admin", "_blank", "noopener,noreferrer");
    expect(screen.queryByTitle("DNS")).toBeNull();
  });

  it("shows nothing for a page window this visit never opened", () => {
    const { container } = render(<WebPage windowId="web:gone" />);
    expect(container.textContent).toBe("");
    expect(findApp("web:gone")).toBeUndefined();
  });
});
