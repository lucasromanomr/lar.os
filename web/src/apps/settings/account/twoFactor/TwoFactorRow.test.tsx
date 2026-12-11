// @vitest-environment happy-dom
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { resetTwoFactorMock, twoFactorMock } from "@/api/mocks/twoFactor";
import { TwoFactorRow } from "./TwoFactorRow";

beforeEach(() => {
  resetTwoFactorMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    return Promise.resolve(twoFactorMock(method, new URL(url, "http://lar.test"), body) ?? Response.error());
  });
});

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

const fill = (dialog: HTMLElement, label: string, value: string) =>
  fireEvent.change(within(dialog).getByLabelText(label), { target: { value } });

describe("TwoFactorRow", () => {
  it("turns two-factor on with the password, the QR code and the first code", async () => {
    render(<ul><TwoFactorRow /></ul>);
    expect(await screen.findByText("Off")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Two-factor/ }));
    let dialog = await screen.findByRole("dialog");
    fill(dialog, "Current password", "wrong");
    fireEvent.click(within(dialog).getByRole("button", { name: "Continue" }));
    expect(await within(dialog).findByRole("alert")).toBeTruthy();
    fill(dialog, "Current password", "secret-pass");
    fireEvent.click(within(dialog).getByRole("button", { name: "Continue" }));
    expect(await within(dialog).findByRole("img", { name: "QR code for your authenticator app" })).toBeTruthy();
    expect(within(dialog).getByText("JBSW Y3DP EHPK 3PXP JBSW Y3DP EHPK 3PXP")).toBeTruthy();
    fill(dialog, "Code from the app", "123456");
    fireEvent.click(within(dialog).getByRole("button", { name: "Turn on" }));
    const codes = await within(dialog).findByRole("list", { name: "Recovery codes" });
    expect(within(codes).getAllByRole("listitem")).toHaveLength(10);
    dialog = screen.getByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(await screen.findByText("On")).toBeTruthy();
  });

  it("turns it off after the password", async () => {
    render(<ul><TwoFactorRow /></ul>);
    fireEvent.click(await screen.findByRole("button", { name: /Two-factor/ }));
    const setup = await screen.findByRole("dialog");
    fill(setup, "Current password", "secret-pass");
    fireEvent.click(within(setup).getByRole("button", { name: "Continue" }));
    fill(setup, "Code from the app", await within(setup).findByLabelText("Code from the app").then(() => "123456"));
    fireEvent.click(within(setup).getByRole("button", { name: "Turn on" }));
    fireEvent.click(await within(setup).findByRole("button", { name: "Done" }));
    fireEvent.click(await screen.findByRole("button", { name: /Two-factor/ }));
    const manage = await screen.findByRole("dialog");
    expect(within(manage).getByText(/Recovery codes left: 10/)).toBeTruthy();
    fill(manage, "Current password", "secret-pass");
    fireEvent.click(within(manage).getByRole("button", { name: "Turn off" }));
    expect(await screen.findByText("Off")).toBeTruthy();
  });
});
