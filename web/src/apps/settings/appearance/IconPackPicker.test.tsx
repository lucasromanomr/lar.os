// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import { IconPackPicker } from "./IconPackPicker";

afterEach(() => localStorage.clear());

describe("IconPackPicker", () => {
  it("lists every pack with a preview and picks one", async () => {
    render(<IconPackPicker />);
    const radios = screen.getAllByRole("radio");
    expect(radios).toHaveLength(7);
    expect(radios[0]?.getAttribute("aria-checked")).toBe("true");
    for (const radio of radios) expect(radio.querySelectorAll("svg")).toHaveLength(4);
    await userEvent.click(screen.getByRole("radio", { name: "Tabler" }));
    expect(screen.getByRole("radio", { name: "Tabler" }).getAttribute("aria-checked")).toBe("true");
    expect(localStorage.getItem("lar.iconPack")).toBe("tabler");
  });
});
