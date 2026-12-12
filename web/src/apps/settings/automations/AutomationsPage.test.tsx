// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { AppIconsProvider } from "@/shell/common/presence/useAppIcons";
import { setTransport } from "@/api/client";
import { automationsMock } from "@/api/mocks/automations";
import { json } from "@/api/mocks/respond";
import { AutomationsPage } from "./AutomationsPage";

function useMock() {
  setTransport((url, init) => {
    const u = new URL(url, "http://lar.test");
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    if (u.pathname === "/api/v1/apps") return Promise.resolve(json(200, { dockerAvailable: true, apps: [{ id: "immich", name: "Immich" }], otherContainers: [] }));
    return Promise.resolve(automationsMock(init?.method ?? "GET", u, body) ?? Response.error());
  });
}

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("AutomationsPage", () => {
  it("shows each rule in words and runs one now", async () => {
    useMock();
    render(<AutomationsPage />, { wrapper: AppIconsProvider });
    expect(await screen.findByText("Every day at 04:00 → restart Immich")).toBeTruthy();
    fireEvent.click(screen.getAllByRole("button", { name: "Run Now" })[1]!);
    await waitFor(() => expect(screen.getAllByText(/^Last run/)).toHaveLength(2));
  });

  it("turns one off", async () => {
    useMock();
    render(<AutomationsPage />, { wrapper: AppIconsProvider });
    const toggle = await screen.findByRole("switch", { name: "Turn on CPU quente" });
    fireEvent.click(toggle);
    await waitFor(() => expect((toggle as HTMLInputElement).checked).toBe(false));
  });
});
