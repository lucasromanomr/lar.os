// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { WidgetView } from "../../handheld/home/WidgetView";
import { type HomeWidget, newWidget } from "../../handheld/home/widgetModel";

const clock = (patch: Partial<HomeWidget>): HomeWidget => ({ ...newWidget("clock", "clock"), ...patch });
const draw = (widget: HomeWidget) => render(<WidgetView widget={widget} metrics={null} summary={null} />);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-07-01T12:00:00Z"));
});
afterEach(() => vi.useRealTimers());

describe("ClockWidget", () => {
  it("shows the time and the date", () => {
    draw(clock({}));
    expect(screen.getByRole("region", { name: "Clock" })).toBeTruthy();
    expect(document.querySelector("time")?.textContent).toMatch(/\d{2}:\d{2}/);
  });

  it("lists other cities only when there is room", () => {
    const cities = ["Asia/Tokyo", "Europe/Lisbon"];
    const { unmount } = draw(clock({ cities }));
    expect(screen.queryByRole("list", { name: "Other cities" })).toBeNull();
    unmount();
    draw(clock({ cities, size: "wide" }));
    expect(screen.getByRole("list", { name: "Other cities" }).textContent).toContain("Tokyo");
  });

  it("draws a face with the time as its name", () => {
    draw(clock({ face: "analog", info: ["seconds"] }));
    expect(screen.getByRole("img").getAttribute("aria-label")).toMatch(/\d{2}:\d{2}:\d{2}/);
  });

  it("follows the widget's look", () => {
    draw(clock({ style: "tinted", tone: "pink" }));
    const frame = screen.getByRole("region", { name: "Clock" });
    expect(frame.dataset.style).toBe("tinted");
    expect(frame.dataset.tone).toBe("pink");
  });
});

describe("NoteWidget", () => {
  it("shows the note, or how to write one", () => {
    const { unmount } = draw({ ...newWidget("note", "note"), note: "Buy milk" });
    expect(screen.getByText("Buy milk")).toBeTruthy();
    unmount();
    draw(newWidget("note", "note"));
    expect(screen.getByText("Write something in Customize.")).toBeTruthy();
  });
});
