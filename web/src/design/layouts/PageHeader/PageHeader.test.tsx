// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { PageHeader } from "./PageHeader";

describe("PageHeader", () => {
  it("shows the title as a heading", () => {
    render(<PageHeader eyebrow="System" title="General" />);
    expect(screen.getByRole("heading", { name: "General" })).toBeTruthy();
  });

  it("drops the empty heading when only a control is given", () => {
    render(<PageHeader title="" leading={<button type="button">Back</button>} />);
    expect(screen.queryByRole("heading")).toBeNull();
    expect(screen.getByRole("button", { name: "Back" })).toBeTruthy();
  });
});
