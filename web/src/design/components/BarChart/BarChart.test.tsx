// @vitest-environment happy-dom
import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { BarChart } from "./BarChart";

const DATA = [
  { label: "Mon", value: 1, description: "Monday" },
  { label: "Tue", value: 2, description: "Tuesday" },
  { label: "Wed", value: 4, description: "Wednesday" },
];

describe("BarChart", () => {
  it("names the chart and reads each bar with its value", () => {
    render(<BarChart label="Energy this week" data={DATA} formatValue={(v) => `${v} kWh`} />);
    const chart = screen.getByRole("figure", { name: "Energy this week" });
    const items = within(chart).getAllByRole("listitem");
    expect(items).toHaveLength(3);
    expect(items[0]?.textContent).toContain("Monday: 1 kWh");
  });

  it("scales bars to the tallest value and marks the current period", () => {
    const { container } = render(<BarChart label="x" data={DATA} formatValue={String} highlightLast />);
    const items = container.querySelectorAll("li");
    const heights = [...items].map((li) => (li.firstElementChild as HTMLElement).style.height);
    expect(heights).toEqual(["25%", "50%", "100%"]);
    expect(items[2]?.hasAttribute("data-current")).toBe(true);
    expect(items[0]?.hasAttribute("data-current")).toBe(false);
  });
});
