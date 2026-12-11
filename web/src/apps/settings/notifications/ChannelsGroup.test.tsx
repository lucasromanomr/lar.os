// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { notificationsMock } from "@/api/mocks/notifications";
import { ChannelsGroup } from "./ChannelsGroup";

function useMock() {
  setTransport((url, init) => {
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    return Promise.resolve(notificationsMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("ChannelsGroup", () => {
  it("lists a destination and sends it a test", async () => {
    useMock();
    render(<ChannelsGroup />);
    expect(await screen.findByText("Celular")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Test" }));
    expect(await screen.findByText("Test sent to Celular.")).toBeTruthy();
  });

  it("turns a destination off", async () => {
    useMock();
    render(<ChannelsGroup />);
    const toggle = await screen.findByRole("switch", { name: "Send to Celular" });
    await waitFor(() => expect((toggle as HTMLInputElement).checked).toBe(true));
    fireEvent.click(toggle);
    await waitFor(() => expect((toggle as HTMLInputElement).checked).toBe(false));
  });
});
