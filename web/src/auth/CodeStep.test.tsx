// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { secondFactorMock } from "@/api/mocks/twoFactor";
import { CodeStep } from "./CodeStep";

beforeEach(() => {
  setTransport((_url, init) => {
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    if (body?.challenge !== "c1") return Promise.resolve(new Response(JSON.stringify({ error: "x", code: "two_factor_challenge_expired" }), { status: 400 }));
    return Promise.resolve(secondFactorMock(body, () => {}));
  });
});

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

const type = (code: string) => {
  fireEvent.change(screen.getByRole("textbox", { name: "Code" }), { target: { value: code } });
  fireEvent.click(screen.getByRole("button", { name: "Verify" }));
};

describe("CodeStep", () => {
  it("signs in with the right code and says so when it is wrong", async () => {
    const onDone = vi.fn();
    render(<CodeStep challenge="c1" onDone={onDone} onRestart={vi.fn()} />);
    type("000000");
    expect(await screen.findByText(/That code is not right/)).toBeTruthy();
    type("123 456");
    await waitFor(() => expect(onDone).toHaveBeenCalledWith({ username: "lucas", role: "admin" }));
  });

  it("goes back to the password when the sign-in expired", async () => {
    const onRestart = vi.fn();
    render(<CodeStep challenge="old" onDone={vi.fn()} onRestart={onRestart} />);
    type("123456");
    await waitFor(() => expect(onRestart).toHaveBeenCalledWith(expect.stringMatching(/Type your password again/)));
  });
});
