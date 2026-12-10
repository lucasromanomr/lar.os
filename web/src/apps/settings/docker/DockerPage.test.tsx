// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { dockerSpaceMock } from "@/api/mocks/dockerSpace";
import { DockerPage } from "./DockerPage";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

/** Serves the page from the `VITE_MOCK` backend and records every call. */
function serveMock(calls: string[]) {
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    calls.push(`${method} ${url}`);
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    return Promise.resolve(dockerSpaceMock(method, new URL(url, "http://lar.test"), body) ?? new Response(null, { status: 404 }));
  });
}

describe("DockerPage", () => {
  it("reviews, asks before removing, then shows what was freed", async () => {
    const calls: string[] = [];
    serveMock(calls);
    render(<DockerPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Review" }));
    expect(await screen.findByText("Kept to undo the last update")).toBeTruthy();
    expect(calls.some((c) => c.includes("/clean"))).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: /^Clean up/ }));
    const dialog = await screen.findByRole("dialog");
    expect(calls.some((c) => c.includes("/clean"))).toBe(false);
    fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(calls).toContain("POST /api/v1/docker/space/clean"));
    expect(await screen.findByText(/freed$/)).toBeTruthy();
  });

  it("cannot review with every category off", async () => {
    serveMock([]);
    render(<DockerPage />);
    await screen.findByRole("button", { name: "Review" });
    for (const name of ["Stopped containers", "Unused images", "Build cache"]) {
      fireEvent.click(screen.getByRole("switch", { name }));
    }
    expect((screen.getByRole("button", { name: "Review" }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByText("Choose at least one category.")).toBeTruthy();
  });
});
