// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Select } from "./Select";

const OPTIONS = [
  { value: "daily", label: "Every day" },
  { value: "weekly", label: "Every week" },
] as const;

describe("Select", () => {
  it("is a labelled combobox showing the current value", () => {
    render(<Select label="Repeat" options={OPTIONS} value="weekly" onChange={() => {}} />);
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Repeat" });
    expect(select.value).toBe("weekly");
    expect(screen.getAllByRole("option")).toHaveLength(2);
  });

  it("reports the picked option", () => {
    const onChange = vi.fn();
    render(<Select label="Repeat" options={OPTIONS} value="weekly" onChange={onChange} />);
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "daily" } });
    expect(onChange).toHaveBeenCalledWith("daily");
  });
});
