// @vitest-environment happy-dom
import { addressBarVisible } from "@/apps/web/addressBar";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { linkOpening } from "./linkOpening";
import { LinkDialog } from "./LinkDialog";
import { getLinks, resetLinks } from "./linksStore";

const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status });

describe("LinkDialog", () => {
  afterEach(() => {
    resetLinks();
    localStorage.clear();
  });

  it("adds a link, putting https:// in front of a bare host", async () => {
    const sent: unknown[] = [];
    setTransport(async (_input, init) => {
      const body = JSON.parse(String(init?.body)) as { title: string; url: string };
      sent.push(body);
      return json(201, { id: 7, ...body, createdAt: "2026-12-10T00:00:00Z" });
    });
    const onClose = vi.fn();
    render(<LinkDialog onClose={onClose} />);
    const destination = screen.getByLabelText("Open on this device in") as HTMLSelectElement;
    expect(destination.value).toBe("tab");
    expect(screen.queryByRole("switch", { name: "Show address bar" })).toBeNull();
    fireEvent.change(destination, { target: { value: "window" } });
    fireEvent.click(screen.getByRole("switch", { name: "Show address bar" }));
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: " Router " } });
    fireEvent.change(screen.getByLabelText("Address"), { target: { value: "192.168.1.1" } });
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await waitFor(() => expect(onClose).toHaveBeenCalledOnce());
    expect(sent).toEqual([{ title: "Router", url: "https://192.168.1.1", icon: "favicon" }]);
    expect(getLinks().links.map((l) => l.id)).toEqual([7]);
    expect(addressBarVisible("web:link:7")).toBe(false);
    expect(linkOpening(getLinks().links[0])).toBe("window");
  });

  it("shows a translated message when the server refuses the address", async () => {
    setTransport(async () => json(400, { error: "the address must start with http", code: "invalid" }));
    const onClose = vi.fn();
    render(<LinkDialog onClose={onClose} />);
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "Bad" } });
    fireEvent.change(screen.getByLabelText("Address"), { target: { value: "javascript:alert(1)" } });
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(await screen.findByText(/starts with http:\/\/ or https:\/\//)).toBeTruthy();
    expect(onClose).not.toHaveBeenCalled();
  });
});
