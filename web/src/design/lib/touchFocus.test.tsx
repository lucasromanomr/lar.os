// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Dialog } from "../components/Dialog/Dialog";
import { TextField } from "../components/TextField/TextField";
import { touchScreen } from "./touchFocus";

const pointer = (coarse: boolean) =>
  vi.spyOn(window, "matchMedia").mockImplementation((query: string) => ({ matches: coarse && query === "(pointer: coarse)", media: query, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList);

const form = () => (
  <Dialog open onOpenChange={() => {}} title="Add" actions={null}>
    <TextField label="Name" autoFocus />
  </Dialog>
);

afterEach(() => vi.restoreAllMocks());

describe("touch focus", () => {
  it("knows a finger from a mouse", () => {
    pointer(true);
    expect(touchScreen()).toBe(true);
    pointer(false);
    expect(touchScreen()).toBe(false);
  });

  it("keeps autofocus with a mouse", () => {
    pointer(false);
    render(form());
    expect(document.activeElement).toBe(screen.getByLabelText("Name"));
  });

  it("focuses the dialog, not its field, on touch, so no keyboard comes up", () => {
    pointer(true);
    render(form());
    expect(document.activeElement).toBe(screen.getByRole("dialog"));
  });
});
