import { describe, expect, it } from "vitest";
import { MAX_CITIES, MAX_NOTE, type WidgetList, homeCells, isTimeZone, newWidget, parseWidgets, patchWidget, toggleInfo } from "./widgetModel";

const list = (...widgets: WidgetList["widgets"]): WidgetList => ({ widgets });

describe("new widgets", () => {
  it("start with every detail on except seconds", () => {
    expect(newWidget("clock", "clock")).toEqual({ id: "clock", kind: "clock", size: "small", info: ["date", "cities"] });
    expect(newWidget("note", "note")).toEqual({ id: "note", kind: "note", size: "small", info: [] });
  });

  it("take home screen cells by size", () => {
    expect(homeCells("small", 6)).toEqual({ w: 2, h: 2 });
    expect(homeCells("wide", 6)).toEqual({ w: 6, h: 2 });
    expect(homeCells("large", 6)).toEqual({ w: 4, h: 4 });
  });
});

describe("parseWidgets", () => {
  it("keeps a sane look and the kind's own settings", () => {
    const [clock, note] = parseWidgets([
      { id: "c", kind: "clock", size: "large", info: ["seconds"], style: "tinted", tone: "teal", face: "analog", cities: ["Europe/Lisbon", "Asia/Tokyo"] },
      { id: "n", kind: "note", size: "small", info: [], style: "clear", note: "milk" },
    ]);
    expect(clock).toEqual({ id: "c", kind: "clock", size: "large", info: ["seconds"], style: "tinted", tone: "teal", face: "analog", cities: ["Europe/Lisbon", "Asia/Tokyo"] });
    expect(note).toEqual({ id: "n", kind: "note", size: "small", info: [], style: "clear", note: "milk" });
  });

  it("drops what does not belong: bad styles and tones, unknown zones, settings of another kind", () => {
    const [widget] = parseWidgets([{ id: "s", kind: "system", size: "huge", style: "neon", tone: "cyan", face: "analog", cities: ["Europe/Lisbon"], note: "x" }]);
    expect(widget).toEqual({ id: "s", kind: "system", size: "small", info: ["cpu", "memory", "temperature"] });
    const [clock] = parseWidgets([{ id: "c", kind: "clock", cities: ["Mars/Olympus", "UTC", "UTC", 4], style: "glass" }]);
    expect(clock?.cities).toEqual(["UTC"]);
    expect(clock?.style).toBeUndefined();
  });
});

describe("weather widgets", () => {
  it("start with the hours and days on, details off", () => {
    expect(newWidget("weather", "w")).toEqual({ id: "w", kind: "weather", size: "small", info: ["hourly", "daily"] });
  });

  it("keep a sane place only", () => {
    const place = { name: "Campinas", latitude: -22.91, longitude: -47.06 };
    expect(parseWidgets([{ id: "w", kind: "weather", place }])[0]?.place).toEqual(place);
    for (const bad of [{ name: "", latitude: 0, longitude: 0 }, { name: "X", latitude: 95, longitude: 0 }, { name: "X", latitude: 0, longitude: "1" }, "Campinas"]) {
      expect(parseWidgets([{ id: "w", kind: "weather", place: bad }])[0]?.place).toBeUndefined();
    }
    expect(parseWidgets([{ id: "n", kind: "note", place }])[0]?.place).toBeUndefined();
    expect(patchWidget(list(newWidget("weather", "w")), "w", { place }).widgets[0]?.place).toEqual(place);
  });
});

describe("patchWidget", () => {
  const start = list(newWidget("clock", "clock"), newWidget("note", "note"));

  it("changes the look and back to the default", () => {
    const tinted = patchWidget(start, "clock", { style: "tinted", tone: "pink" });
    expect(tinted.widgets[0]).toMatchObject({ style: "tinted", tone: "pink" });
    expect(patchWidget(tinted, "clock", { style: "glass" }).widgets[0]?.style).toBeUndefined();
    expect(tinted.widgets[1]).toBe(start.widgets[1]);
  });

  it("caps cities and note length", () => {
    const zones = ["Europe/Lisbon", "Asia/Tokyo", "America/New_York", "Australia/Sydney"];
    expect(patchWidget(start, "clock", { cities: zones }).widgets[0]?.cities).toHaveLength(MAX_CITIES);
    expect(patchWidget(start, "note", { note: "a".repeat(MAX_NOTE + 50) }).widgets[1]?.note).toHaveLength(MAX_NOTE);
    expect(patchWidget(start, "note", { note: "" }).widgets[1]?.note).toBeUndefined();
  });

  it("keeps the clock's details in their order when one is turned on", () => {
    expect(toggleInfo(start, "clock", "seconds").widgets[0]?.info).toEqual(["date", "seconds", "cities"]);
  });
});

describe("isTimeZone", () => {
  it("knows real zones only", () => {
    expect(isTimeZone("America/Sao_Paulo")).toBe(true);
    expect(isTimeZone("Nowhere/Town")).toBe(false);
  });
});
