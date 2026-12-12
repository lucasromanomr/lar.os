import { describe, expect, it } from "vitest";
import { type AppEntry, addToDock, addToDockAt, dockIds, hideApp, homeEntries, removeFromDock, reorderDock, showApp } from "./homeApps";
import { DEFAULT_LAYOUT, PAGE_BREAK, parseLayout } from "./homeLayout";

const known = ["a", "b", "c", "d", "e"];
const layout = (apps: string[], extra = {}) => ({ ...DEFAULT_LAYOUT, apps, ...extra });
const ids = (entries: AppEntry[]) => entries.map((e) => (e.kind === "app" ? e.id : PAGE_BREAK)).join("");

describe("homeEntries", () => {
  it("leaves out hidden and Dock apps and appends new ones", () => {
    expect(ids(homeEntries(layout(["c", "a"], { hidden: ["b"] }), known, ["d"]))).toBe("cae");
  });
  it("keeps breaks between apps only", () => {
    expect(ids(homeEntries(layout(["|", "a", "|", "|", "b", "|"]), ["a", "b"], []))).toBe("a|b");
    expect(ids(homeEntries(layout(["a", "|", "x"]), ["a"], []))).toBe("a");
  });
});

describe("hiding and the Dock", () => {
  it("hides and brings back at the end", () => {
    const hidden = hideApp(layout(["a", "b"]), "a");
    expect(hidden.hidden).toEqual(["a"]);
    expect(showApp(hidden, "a")).toMatchObject({ hidden: [], apps: ["b", "a"] });
  });
  it("adds to the Dock up to the limit and takes out again", () => {
    const base = layout(["a"]);
    const current = dockIds(base, known, ["b", "c"]);
    expect(current).toEqual(["b", "c"]);
    const added = addToDock(base, current, "a", 3);
    expect(added.dock).toEqual(["b", "c", "a"]);
    expect(addToDock(added, ["b", "c", "a"], "d", 3)).toBe(added);
    expect(removeFromDock(added, ["b", "c", "a"], "b")).toMatchObject({ dock: ["c", "a"], apps: ["a", "b"] });
  });
  it("temporarily puts overflow Dock apps on the home screen and preserves them while editing", () => {
    const base = layout([], { dock: ["missing", "a", "b", "c", "d"] });
    const current = dockIds(base, known, [], 2);
    expect(current).toEqual(["a", "b"]);
    expect(ids(homeEntries(base, known, current))).toBe("cde");
    expect(dockIds(reorderDock(base, current, 0, 1), known, [], 4)).toEqual(["b", "a", "c", "d"]);
    expect(dockIds(removeFromDock(base, current, "b"), known, [], 4)).toEqual(["a", "c", "d"]);
  });
  it("parses the new fields and drops repeats", () => {
    expect(parseLayout({ widgets: [], apps: ["a", "|", "a", "|"], hidden: ["x", "x"], dock: ["d", "|"] })).toMatchObject({ apps: ["a", "|", "|"], hidden: ["x"], dock: ["d"] });
    expect(parseLayout({ widgets: [], apps: [] }).dock).toBeNull();
  });
});

describe("dropping into the Dock", () => {
  it("puts the app where it was dropped", () => {
    const hiddenX = { ...DEFAULT_LAYOUT, hidden: ["x"] };
    const next = addToDockAt(hiddenX, ["a", "b"], "x", 1, 4);
    expect(next.dock).toEqual(["a", "x", "b"]);
    expect(next.hidden).toEqual([]);
  });

  it("ignores a full Dock or an app already in it", () => {
    expect(addToDockAt(DEFAULT_LAYOUT, ["a", "b"], "c", 0, 2)).toBe(DEFAULT_LAYOUT);
    expect(addToDockAt(DEFAULT_LAYOUT, ["a", "b"], "a", 0, 4)).toBe(DEFAULT_LAYOUT);
  });
});
