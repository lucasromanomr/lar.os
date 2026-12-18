// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useElementWidth } from "../../hooks/useElementWidth";
import { ChoiceField } from "./ChoiceField";

vi.mock("../../hooks/useElementWidth", () => ({ useElementWidth: vi.fn() }));

it("preserves the selection and accessible label when a window narrows", () => {
  const options = ["System", "Kernel", "Service"].map((label) => ({ label, value: label }));
  const change = vi.fn();
  const control = () => <ChoiceField label="Source" options={options} value="Kernel" onChange={change} />;
  vi.mocked(useElementWidth).mockReturnValue(640);
  const { rerender } = render(control());
  expect(screen.getByRole("radio", { name: "Kernel" }).getAttribute("aria-checked")).toBe("true");
  vi.mocked(useElementWidth).mockReturnValue(300);
  rerender(control());
  const picker = screen.getByRole("combobox", { name: "Source" });
  expect(screen.queryByRole("radiogroup")).toBeNull();
  expect((picker as HTMLSelectElement).value).toBe("Kernel");
  fireEvent.change(picker, { target: { value: "System" } });
  expect(change).toHaveBeenCalledWith("System");
});
