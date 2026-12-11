// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { WidgetSettings } from "./WidgetSettings";
import { type WidgetList, newWidget } from "./widgetModel";

let latest: WidgetList = { widgets: [] };

function Harness({ start }: { start: WidgetList }) {
  const [list, setList] = useState(start);
  const update = (change: (l: WidgetList) => WidgetList) =>
    setList((l) => {
      latest = change(l);
      return latest;
    });
  return <WidgetSettings id={list.widgets[0]?.id ?? ""} widgets={list.widgets} update={update} onClose={() => {}} />;
}

describe("WidgetSettings", () => {
  it("changes size, style and colour", () => {
    render(<Harness start={{ widgets: [newWidget("system", "system")] }} />);
    fireEvent.click(screen.getByRole("radio", { name: "Large" }));
    fireEvent.click(screen.getByRole("radio", { name: "Tinted" }));
    fireEvent.click(screen.getByRole("radio", { name: "Teal" }));
    expect(latest.widgets[0]).toMatchObject({ size: "large", style: "tinted", tone: "teal" });
    expect(screen.getByRole("radio", { name: "Teal" }).getAttribute("aria-checked")).toBe("true");
  });

  it("adds and removes a clock's cities and switches its face", () => {
    render(<Harness start={{ widgets: [{ ...newWidget("clock", "clock"), size: "wide" }] }} />);
    fireEvent.change(screen.getByLabelText("Add a city"), { target: { value: "Asia/Tokyo" } });
    expect(latest.widgets[0]?.cities).toEqual(["Asia/Tokyo"]);
    fireEvent.click(screen.getByRole("button", { name: "Remove Tokyo" }));
    expect(latest.widgets[0]?.cities).toBeUndefined();
    fireEvent.click(screen.getByRole("radio", { name: "Analog" }));
    expect(latest.widgets[0]?.face).toBe("analog");
  });

  it("saves a note as it is typed", () => {
    render(<Harness start={{ widgets: [newWidget("note", "note")] }} />);
    fireEvent.change(screen.getByLabelText("Note"), { target: { value: "Buy milk" } });
    expect(latest.widgets[0]?.note).toBe("Buy milk");
  });
});
