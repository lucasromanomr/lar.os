import { describe, expect, it } from "vitest";
import { back, current, forward, startHistory, visit } from "./history";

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
