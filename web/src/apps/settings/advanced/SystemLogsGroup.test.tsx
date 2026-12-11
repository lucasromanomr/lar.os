// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { journalMock } from "@/api/mocks/journal";
import { SystemLogsGroup } from "./SystemLogsGroup";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("SystemLogsGroup", () => {
  it("shows the LarOS log first and switches to the kernel's", async () => {
    const calls: string[] = [];
    setTransport((url, init) => {
      calls.push(url);
      return Promise.resolve(journalMock(init?.method ?? "GET", new URL(url, "http://lar.test"), undefined) ?? new Response(null, { status: 404 }));
    });
    render(<SystemLogsGroup />);
    expect(await screen.findByText(/store catalog refreshed/)).toBeTruthy();
    expect(calls[0]).toContain("source=lar");

    fireEvent.click(screen.getByRole("radio", { name: "Kernel" }));
    expect(await screen.findByText(/new SuperSpeed USB device/)).toBeTruthy();
    expect(screen.queryByText(/store catalog refreshed/)).toBeNull();
  });

  it("says the log could not be read", async () => {
    setTransport(() => Promise.resolve(new Response(JSON.stringify({ error: "x", code: "unavailable" }), { status: 503 })));
    render(<SystemLogsGroup />);
    expect(await screen.findByText("The logs could not be read")).toBeTruthy();
  });
});
