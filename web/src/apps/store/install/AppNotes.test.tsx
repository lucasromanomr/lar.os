// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AppNotes } from "./AppNotes";

const notes = { en: "User: `admin`\nPassword: `<b>casaos</b>`", ptBr: null };

afterEach(() => vi.unstubAllGlobals());

describe("AppNotes", () => {
  it("shows the values as inline code and never as HTML", () => {
    const { container } = render(<AppNotes notes={notes} />);
    expect(screen.getByRole("heading", { name: "Sign-in and notes" })).toBeTruthy();
    const codes = [...container.querySelectorAll("code")].map((c) => c.textContent);
    expect(codes).toEqual(["admin", "<b>casaos</b>"]);
    expect(container.querySelector("b")).toBeNull();
  });

  it("copies the text without backticks", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    render(<AppNotes notes={notes} />);
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy());
    expect(writeText).toHaveBeenCalledWith("User: admin\nPassword: <b>casaos</b>");
  });

  it("says so when the clipboard is not there", async () => {
    vi.stubGlobal("navigator", { clipboard: { writeText: vi.fn().mockRejectedValue(new Error("no")) } });
    render(<AppNotes notes={notes} />);
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});
