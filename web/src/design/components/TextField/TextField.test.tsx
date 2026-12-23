// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SearchField } from "./SearchField";
import { TextArea } from "./TextArea";
import { TextField } from "./TextField";
import styles from "./TextField.module.css";

describe("TextField", () => {
  it("announces a visible suffix without putting it in the submitted value", () => {
    render(<TextField label="Name" suffix=".example.com" defaultValue="tv" />);
    const input = screen.getByRole<HTMLInputElement>("textbox", { name: "Name" });
    expect(input.value).toBe("tv");
    expect(document.getElementById(input.getAttribute("aria-describedby") ?? "")?.textContent).toBe(".example.com");
  });

  it("links the label and the error to the input", () => {
    render(<TextField label="Password" error="Too short" />);
    const input = screen.getByLabelText("Password");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    const describedBy = input.getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(describedBy)?.textContent).toBe("Too short");
  });

  it.each([false, true])("keeps a single field surface for valid and invalid input (suffix: %s)", (suffix) => {
    const props = { label: "Address", suffix: suffix ? ".example.com" : undefined };
    const { rerender } = render(<TextField {...props} />);
    const input = screen.getByRole("textbox");
    const surface = suffix ? input.parentElement : input;
    expect(surface?.classList.contains("sq")).toBe(true);
    expect(input.classList.contains(styles.suffixInput ?? "")).toBe(suffix);
    expect(input.classList.contains("sq")).toBe(!suffix);
    expect(input.hasAttribute("aria-invalid")).toBe(false);
    input.focus();
    expect(document.activeElement).toBe(input);
    rerender(<TextField {...props} error="Already in use" />);
    expect(document.activeElement).toBe(input);
    expect(input.getAttribute("aria-invalid")).toBe("true");
    const description = input.getAttribute("aria-describedby")?.split(" ") ?? [];
    expect(description.map((id) => document.getElementById(id)?.textContent))
      .toEqual(suffix ? [".example.com", "Already in use"] : ["Already in use"]);
    input.blur();
    expect(document.activeElement).not.toBe(input);
  });
});

describe("SearchField", () => {
  it("clears with the button and with Escape", () => {
    const onChange = vi.fn();
    const { rerender } = render(<SearchField value="" onChange={onChange} placeholder="Search" clearLabel="Clear" />);
    expect(screen.queryByRole("button", { name: "Clear" })).toBeNull();
    rerender(<SearchField value="abc" onChange={onChange} placeholder="Search" clearLabel="Clear" />);
    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    fireEvent.keyDown(screen.getByRole("searchbox"), { key: "Escape" });
    expect(onChange).toHaveBeenNthCalledWith(1, "");
    expect(onChange).toHaveBeenNthCalledWith(2, "");
  });
});

describe("TextArea", () => {
  it("is a labelled multi-line field that reports errors", () => {
    render(<TextArea label="Compose" error="Required" code />);
    const area = screen.getByLabelText("Compose");
    expect(area.tagName).toBe("TEXTAREA");
    expect(area.getAttribute("rows")).toBe("6");
    expect(area.getAttribute("aria-invalid")).toBe("true");
  });

  it("keeps the error linked next to a caller's description", () => {
    render(<TextArea label="Notes" error="Too long" aria-describedby="help" />);
    const ids = screen.getByLabelText("Notes").getAttribute("aria-describedby") ?? "";
    expect(ids.split(" ")).toHaveLength(2);
    expect(ids.startsWith("help ")).toBe(true);
  });
});
