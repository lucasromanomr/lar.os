import { describe, expect, it } from "vitest";
import { back, current, forward, sameLocation, startHistory, visit } from "./history";

const dir = (path: string) => ({ kind: "dir", path }) as const;

describe("history", () => {
  it("walks back and forward", () => {
    let h = startHistory();
    h = visit(h, dir("a"));
    h = visit(h, dir("a/b"));
    h = back(h);
    expect(current(h)).toEqual(dir("a"));
    h = forward(h);
    expect(current(h)).toEqual(dir("a/b"));
    expect(forward(h)).toBe(h);
  });

  it("drops forward entries on a new visit and ignores repeats", () => {
    let h = visit(visit(startHistory(), dir("a")), dir("b"));
    h = visit(back(h), { kind: "trash" });
    expect(h.stack).toEqual([dir(""), dir("a"), { kind: "trash" }]);
    expect(visit(h, { kind: "trash" })).toBe(h);
    expect(back(startHistory())).toEqual(startHistory());
  });
});

describe("sameLocation", () => {
  it("tells tag colours apart", () => {
    expect(sameLocation({ kind: "tag", color: "red" }, { kind: "tag", color: "red" })).toBe(true);
    expect(sameLocation({ kind: "tag", color: "red" }, { kind: "tag", color: "blue" })).toBe(false);
    expect(sameLocation({ kind: "recents" }, { kind: "recents" })).toBe(true);
  });
});
