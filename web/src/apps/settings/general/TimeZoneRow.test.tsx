// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { TimeZoneRow } from "./TimeZoneRow";

describe("TimeZoneRow", () => {
  it("offers a picker normally", () => {
    render(<TimeZoneRow timezone="America/Sao_Paulo" />);
    expect(screen.getByRole("combobox", { name: "Time zone" })).toBeTruthy();
  });

  it("only shows the zone in trial mode, saying why", () => {
    render(<TimeZoneRow timezone="America/Sao_Paulo" locked />);
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.getByText("America/Sao Paulo")).toBeTruthy();
    expect(screen.getByText("The server controls the time zone during the trial.")).toBeTruthy();
  });
});
