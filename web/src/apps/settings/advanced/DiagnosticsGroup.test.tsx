// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { DiagnosticsGroup } from "./DiagnosticsGroup";

describe("DiagnosticsGroup", () => {
  it("offers the report and asks before restarting LarOS", async () => {
    render(<DiagnosticsGroup />);
    expect(screen.getByText("Support report")).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    expect(await screen.findByRole("dialog", { name: "Restart LarOS?" })).toBeTruthy();
  });
});
