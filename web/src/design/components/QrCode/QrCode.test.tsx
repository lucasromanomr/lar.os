// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { QrCode, qrPath } from "./QrCode";

describe("QrCode", () => {
  it("draws the modules of the encoded text with its border", () => {
    const { size, path } = qrPath("otpauth://totp/LarOS:lucas?secret=ABC");
    expect(size).toBeGreaterThan(21);
    expect(path.startsWith("M2 2h1v1h-1z")).toBe(true);
    expect(qrPath("other text").path).not.toBe(path);
  });

  it("is an image with the given name", () => {
    render(<QrCode value="hello" label="Setup code" />);
    expect(screen.getByRole("img", { name: "Setup code" })).toBeTruthy();
  });
});
