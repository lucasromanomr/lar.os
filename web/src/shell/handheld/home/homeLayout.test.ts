import { describe, expect, it } from "vitest";
import { DEFAULT_LAYOUT, MAX_WIDGETS, addWidget, move, ordered, parseLayout, removeWidget, resizeWidget, toggleInfo } from "./homeLayout";

describe("parseLayout", () => {
  it("gives the default for anything unreadable", () => {
    expect(parseLayout(null)).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout({ widgets: "x", apps: [] })).toEqual(DEFAULT_LAYOUT);
  });
  it("drops unknown kinds, repeated ids and unknown details, and fixes sizes", () => {
    const layout = parseLayout({
      widgets: [
        { id: "a", kind: "system", size: "huge", info: ["cpu", "bogus"] },
        { id: "a", kind: "storage" },
        { id: "b", kind: "weather" },
        { id: "c", kind: "network", info: [] },
      ],
      apps: ["files", 3, "files", "store"],
    });
    expect(layout.widgets).toEqual([
      { id: "a", kind: "system", size: "small", info: ["cpu"] },
      { id: "c", kind: "network", size: "wide", info: ["download", "upload", "chart"] },
    ]);
    expect(layout.apps).toEqual(["files", "store"]);
  });
});

describe("ordered", () => {
  it("follows the saved order and appends what it does not know", () => {
    const items = [{ id: "a" }, { id: "b" }, { id: "c" }, { id: "d" }];
    expect(ordered(items, ["c", "x", "a"]).map((i) => i.id)).toEqual(["c", "a", "b", "d"]);
  });
});

describe("move", () => {
  it("moves forward and back", () => {
    expect(move(["a", "b", "c", "d"], 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(move(["a", "b", "c", "d"], 3, 0)).toEqual(["d", "a", "b", "c"]);
  });
});

describe("widget edits", () => {
  it("adds under a fresh id and stops at the limit", () => {
    const once = addWidget(DEFAULT_LAYOUT, "system");
    expect(once.widgets.at(-1)).toEqual({ id: "system-2", kind: "system", size: "small", info: ["cpu", "memory", "temperature"] });
    let full = DEFAULT_LAYOUT;
    for (let i = 0; i < MAX_WIDGETS + 3; i++) full = addWidget(full, "uptime");
    expect(full.widgets).toHaveLength(MAX_WIDGETS);
  });
  it("removes and resizes one widget", () => {
    expect(removeWidget(DEFAULT_LAYOUT, "system").widgets.map((w) => w.id)).toEqual(["storage", "network"]);
    expect(resizeWidget(DEFAULT_LAYOUT, "storage", "wide").widgets[0]?.size).toBe("wide");
  });
  it("toggles details in their natural order and never hides the last one", () => {
    let layout = toggleInfo(DEFAULT_LAYOUT, "system", "cpu");
    expect(layout.widgets[1]?.info).toEqual(["memory", "temperature"]);
    layout = toggleInfo(layout, "system", "cpu");
    expect(layout.widgets[1]?.info).toEqual(["cpu", "memory", "temperature"]);
    layout = toggleInfo(toggleInfo(layout, "system", "cpu"), "system", "memory");
    expect(toggleInfo(layout, "system", "temperature").widgets[1]?.info).toEqual(["temperature"]);
  });
});
