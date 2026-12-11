// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { passkeysMock, resetPasskeysMock } from "@/api/mocks/passkeys";
import { PasskeysDialog } from "./PasskeysDialog";
import { passkeyName } from "./passkeyName";

beforeEach(() => {
  resetPasskeysMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    return Promise.resolve(passkeysMock(method, new URL(url, "http://lar.test"), undefined) ?? Response.error());
  });
});

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("PasskeysDialog", () => {
  it("lists passkeys, says where the others work and removes one", async () => {
    const onChanged = vi.fn();
    render(<PasskeysDialog onClose={vi.fn()} onChanged={onChanged} />);
    expect(await screen.findByText("Safari on iPhone")).toBeTruthy();
    expect(screen.getByText(/works on laros\.tail1234\.ts\.net/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Remove Safari on iPhone" }));
    await waitFor(() => expect(onChanged).toHaveBeenCalledWith(1));
    expect(screen.queryByText("Safari on iPhone")).toBeNull();
  });

  it("explains when this page can't make passkeys", async () => {
    render(<PasskeysDialog onClose={vi.fn()} onChanged={vi.fn()} />);
    expect(await screen.findByText(/Passkeys need HTTPS/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Add passkey" }).hasAttribute("disabled")).toBe(true);
  });

  it("names a passkey after the browser and system", () => {
    const iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1";
    expect(passkeyName(iphone)).toBe("Safari on iPhone");
  });
});
