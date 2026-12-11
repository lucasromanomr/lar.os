// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { accountMock, resetAccountMock } from "@/api/mocks/account";
import { AccountPage } from "./AccountPage";
import { resetProfileStore } from "./profileStore";

const sent: Array<{ method: string; path: string; body: unknown }> = [];

beforeEach(() => {
  resetProfileStore();
  resetAccountMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    const parsed = new URL(url, "http://lar.test");
    if (method !== "GET") sent.push({ method, path: parsed.pathname, body });
    return Promise.resolve(accountMock(method, parsed, body) ?? Response.error());
  });
});

afterEach(() => {
  sent.length = 0;
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("AccountPage", () => {
  it("shows the profile and saves a new name on Enter", async () => {
    render(<AccountPage />);
    expect(await screen.findByText("Lucas Romano")).toBeTruthy();
    const field = screen.getByRole("textbox", { name: "Name" });
    fireEvent.change(field, { target: { value: "Lucas R." } });
    fireEvent.blur(field);
    await waitFor(() => expect(sent).toContainEqual({ method: "PATCH", path: "/api/v1/account/profile", body: { displayName: "Lucas R." } }));
    expect(await screen.findByText("Lucas R.")).toBeTruthy();
  });

  it("lists sessions and signs one out", async () => {
    render(<AccountPage />);
    expect(await screen.findByText("Safari on Mac")).toBeTruthy();
    expect(screen.getByText(/^This browser/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Sign out Chrome on Windows" }));
    await waitFor(() => expect(screen.queryByText("Chrome on Windows")).toBeNull());
    expect(sent.at(-1)).toMatchObject({ method: "DELETE", path: "/api/v1/account/sessions/3" });
  });

  it("asks before signing out every other browser", async () => {
    render(<AccountPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Sign out all other browsers" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Sign out others" }));
    await waitFor(() => expect(screen.queryByText("Safari on iPhone")).toBeNull());
    expect(screen.getByText("Safari on Mac")).toBeTruthy();
  });
});
