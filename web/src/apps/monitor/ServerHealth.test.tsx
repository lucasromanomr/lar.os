// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { useOpenAppRequests } from "@/apps/openRequests";
import { useSettingsRequest } from "@/apps/settings/navigation";
import { ServerHealth } from "./ServerHealth";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

it("links to settings and keeps unavailable checks separate from known risks", async () => {
  const open = vi.fn();
  function Destination() {
    useOpenAppRequests(open);
    return <output aria-label="Selected settings page">{useSettingsRequest().pageId}</output>;
  }
  setTransport(async (url) => {
    if (url.endsWith("/backups")) return Response.json({ available: true, plans: [] });
    if (url.endsWith("/tailscale/exposures")) return Response.json([{ mode: "funnel", active: true }]);
    return new Response(null, { status: 503 });
  });

  render(<><ServerHealth disks={undefined} loadingStorage={false} /><Destination /></>);
  const list = screen.getByRole("list");
  expect(within(list).getByText("Not verified")).toBeTruthy();
  expect(await within(list).findByText("There is no backup plan yet.")).toBeTruthy();
  expect(await within(list).findByText("Public entries found: 1. The list may be incomplete.")).toBeTruthy();
  fireEvent.click(within(list).getByRole("button", { name: /^Backups/ }));
  expect(screen.getByLabelText("Selected settings page").textContent).toBe("backups");
  expect(open).toHaveBeenCalledWith("settings");
});
