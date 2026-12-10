// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { radioGroupItems } from "./radioGroup";

const COLOURS = ["red", "green", "blue"] as const;

function Group() {
  const [value, setValue] = useState<(typeof COLOURS)[number]>("green");
  const item = radioGroupItems(COLOURS, value, setValue);
  return (
    <div role="radiogroup" aria-label="Colour">
      {COLOURS.map((colour) => (
        <button key={colour} type="button" {...item(colour)}>
          {colour}
        </button>
      ))}
    </div>
  );
}

describe("radioGroupItems", () => {
  it("leaves one Tab stop, on the checked option", () => {
    render(<Group />);
    expect(screen.getByRole("radio", { name: "green" }).getAttribute("tabindex")).toBe("0");
    expect(screen.getByRole("radio", { name: "red" }).getAttribute("tabindex")).toBe("-1");
    expect(screen.getByRole("radio", { name: "blue" }).getAttribute("tabindex")).toBe("-1");
  });

  it("moves focus and selection with the arrow keys, wrapping around", () => {
    render(<Group />);
    fireEvent.keyDown(screen.getByRole("radio", { name: "green" }), { key: "ArrowRight" });
    const blue = screen.getByRole("radio", { name: "blue" });
    expect(blue.getAttribute("aria-checked")).toBe("true");
    expect(document.activeElement).toBe(blue);
    fireEvent.keyDown(blue, { key: "ArrowDown" });
    expect(screen.getByRole("radio", { name: "red" }).getAttribute("aria-checked")).toBe("true");
  });

  it("selects on click and ignores other keys", () => {
    render(<Group />);
    fireEvent.keyDown(screen.getByRole("radio", { name: "green" }), { key: "a" });
    expect(screen.getByRole("radio", { name: "green" }).getAttribute("aria-checked")).toBe("true");
    fireEvent.click(screen.getByRole("radio", { name: "red" }));
    expect(screen.getByRole("radio", { name: "red" }).getAttribute("aria-checked")).toBe("true");
  });
});
