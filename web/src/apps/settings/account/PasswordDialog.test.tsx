// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { accountMock, resetAccountMock } from "@/api/mocks/account";
import { PasswordDialog } from "./PasswordDialog";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

function useMock() {
  resetAccountMock();
  setTransport((url, init) => {
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    return Promise.resolve(accountMock(init?.method ?? "GET", new URL(url, "http://lar.test"), body) ?? Response.error());
  });
}

function fill(current: string, next: string, repeat = next) {
  fireEvent.change(screen.getByLabelText("Current password"), { target: { value: current } });
  fireEvent.change(screen.getByLabelText("New password"), { target: { value: next } });
  fireEvent.change(screen.getByLabelText("Repeat the new password"), { target: { value: repeat } });
  fireEvent.click(screen.getAllByRole("button", { name: "Change password" })[0]!);
}

describe("PasswordDialog", () => {
  it("checks the form before sending", () => {
    render(<PasswordDialog username="lucas" onClose={() => {}} onChanged={() => {}} />);
    fill("secret-pass", "brand-new-pass", "brand-new-pas");
    expect(screen.getByRole("alert").textContent).toBe("The two new passwords are different.");
  });

  it("shows the server's answer to a wrong current password", async () => {
    useMock();
    render(<PasswordDialog username="lucas" onClose={() => {}} onChanged={() => {}} />);
    fill("guess-guess", "brand-new-pass");
    expect((await screen.findByRole("alert")).textContent).toBe("The current password is wrong.");
  });

  it("reports success", async () => {
    useMock();
    const changed = vi.fn();
    render(<PasswordDialog username="lucas" onClose={() => {}} onChanged={changed} />);
    fill("secret-pass", "brand-new-pass");
    await waitFor(() => expect(changed).toHaveBeenCalled());
  });
});
