// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { AppIconsProvider } from "@/shell/common/presence/useAppIcons";
import { setTransport } from "@/api/client";
import type { UserDto } from "@/api/generated/UserDto";
import { appsMockRoute } from "@/api/mockApps";
import { appAccessMock, resetAppAccessMock } from "@/api/mocks/appAccess";
import { AppAccessDialog } from "./AppAccessDialog";

const ana = { id: 2, username: "ana", displayName: "Ana", role: "member", avatarUpdatedAt: null, createdAt: "2026-12-11T00:00:00Z" } as unknown as UserDto;
let saved: unknown = null;

beforeEach(() => {
  resetAppAccessMock();
  saved = null;
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    if (method === "PUT") saved = body;
    const parsed = new URL(url, "http://lar.test");
    const apps = parsed.pathname === "/api/v1/apps" ? appsMockRoute(method, parsed) : undefined;
    return Promise.resolve(appAccessMock(method, parsed, body) ?? (apps ? Response.json(apps) : Response.error()));
  });
});

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("AppAccessDialog", () => {
  it("shows the granted apps switched on and saves the new choice", async () => {
    let closed = false;
    render(<AppAccessDialog user={ana} onClose={() => (closed = true)} />, { wrapper: AppIconsProvider });
    const movie = await screen.findByRole("switch", { name: "Movie Night" });
    expect(movie.getAttribute("aria-checked")).toBe("true");
    const dns = screen.getByRole("switch", { name: "DNS Shield" });
    expect(dns.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(dns);
    fireEvent.click(movie);
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(closed).toBe(true));
    expect(saved).toEqual({ apps: ["dns-shield"] });
  });
});
