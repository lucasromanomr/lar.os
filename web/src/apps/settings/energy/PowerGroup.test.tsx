// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { PowerGroup } from "./PowerGroup";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("PowerGroup", () => {
  it("asks before restarting and sends the confirmation", async () => {
    const sent: Array<{ url: string; body: unknown }> = [];
    setTransport((url, init) => {
      sent.push({ url, body: JSON.parse(String(init?.body)) });
      return Promise.resolve(new Response(null, { status: 202 }));
    });
    render(<PowerGroup />);
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    const dialog = await screen.findByRole("dialog");
    expect(sent).toHaveLength(0);
    fireEvent.click(dialog.querySelectorAll("button")[1] as HTMLButtonElement);
    await waitFor(() => expect(sent).toEqual([{ url: "/api/v1/power/restart", body: { confirm: true } }]));
    expect(await screen.findByText(/^Restarting/)).toBeTruthy();
  });
});
