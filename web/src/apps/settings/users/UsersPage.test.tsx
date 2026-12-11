// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { accountMock, resetAccountMock } from "@/api/mocks/account";
import { resetUsersMock, usersMock } from "@/api/mocks/users";
import { resetProfileStore } from "../account/profileStore";
import { UsersPage } from "./UsersPage";

beforeEach(() => {
  resetProfileStore();
  resetAccountMock();
  resetUsersMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    const parsed = new URL(url, "http://lar.test");
    return Promise.resolve(usersMock(method, parsed, body) ?? accountMock(method, parsed, body) ?? Response.error());
  });
});

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("UsersPage", () => {
  it("lists accounts with the signed-in one marked and without actions", async () => {
    render(<UsersPage />);
    expect(await screen.findByText("You · Administrator")).toBeTruthy();
    expect(screen.getByText("ana · Member")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Actions for Lucas Romano" })).toBeNull();
    expect(screen.getByRole("button", { name: "Actions for Ana" })).toBeTruthy();
  });

  it("adds a user", async () => {
    render(<UsersPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Add user" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("User name"), { target: { value: "Bia" } });
    fireEvent.change(within(dialog).getByLabelText("First password"), { target: { value: "bia-password" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    expect(await screen.findByText("bia · Member")).toBeTruthy();
  });

  it("says why a taken name is refused", async () => {
    render(<UsersPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Add user" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText("User name"), { target: { value: "ana" } });
    fireEvent.change(within(dialog).getByLabelText("First password"), { target: { value: "ana-password" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(within(dialog).getByRole("alert").textContent).toBe("The user name ana is already in use."));
  });
});
