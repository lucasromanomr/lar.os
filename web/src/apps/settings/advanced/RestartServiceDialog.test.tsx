// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { RestartServiceDialog } from "./RestartServiceDialog";

vi.mock("./waitForRestart", () => ({ waitForRestart: () => Promise.resolve(true) }));

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("RestartServiceDialog", () => {
  it("asks first, restarts and reloads once LarOS is back", async () => {
    const calls: string[] = [];
    setTransport((url, init) => {
      calls.push(`${init?.method ?? "GET"} ${url}`);
      return Promise.resolve(new Response(null, { status: 202 }));
    });
    const onBack = vi.fn();
    render(<RestartServiceDialog onClose={() => {}} onBack={onBack} />);
    expect(calls).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    await waitFor(() => expect(onBack).toHaveBeenCalled());
    expect(calls).toContain("POST /api/v1/system/restart");
  });

  it("stays open with the reason when the restart is refused", async () => {
    setTransport(() => Promise.resolve(new Response(JSON.stringify({ error: "x", code: "internal" }), { status: 500 })));
    render(<RestartServiceDialog onClose={() => {}} onBack={() => {}} />);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    expect(await screen.findByText("LarOS could not be restarted.")).toBeTruthy();
  });
});
