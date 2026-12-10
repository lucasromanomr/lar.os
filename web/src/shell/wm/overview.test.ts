import { describe, expect, it } from "vitest";
import { overviewLayout } from "./overview";

const bounds = { width: 1440, height: 800 };
const win = (id: string, w = 800, h = 600) => ({ id, rect: { x: 0, y: 0, w, h } });
const inside = (r: { x: number; y: number; w: number; h: number }) =>
  r.x >= 0 && r.y >= 0 && r.x + r.w <= bounds.width && r.y + r.h <= bounds.height;

describe("overviewLayout", () => {
  it("returns nothing without windows", () => {
    expect(overviewLayout([], bounds)).toEqual([]);
  });

  it("never enlarges a small window and centres it", () => {
    const [tile] = overviewLayout([win("a", 400, 300)], bounds);
    expect(tile?.scale).toBe(1);
    expect(tile?.rect.x).toBeCloseTo((1440 - 400) / 2);
  });

  it("puts two wide windows side by side on a wide screen", () => {
    const tiles = overviewLayout([win("a"), win("b")], bounds);
    expect(tiles[0]?.rect.y).toBeCloseTo(tiles[1]?.rect.y ?? -1);
    expect(tiles[0]!.rect.x).toBeLessThan(tiles[1]!.rect.x);
  });

  it("keeps every tile inside the workspace, apart and in order", () => {
    const tiles = overviewLayout(["a", "b", "c", "d", "e"].map((id) => win(id, 1200, 760)), bounds);
    expect(tiles.map((t) => t.id)).toEqual(["a", "b", "c", "d", "e"]);
    for (const tile of tiles) expect(inside(tile.rect)).toBe(true);
    for (let i = 0; i < tiles.length; i += 1)
      for (let j = i + 1; j < tiles.length; j += 1) {
        const a = tiles[i]!.rect;
        const b = tiles[j]!.rect;
        const overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        expect(overlap).toBe(false);
      }
  });

  it("keeps the aspect ratio of each window", () => {
    const [tile] = overviewLayout([win("a", 1600, 900), win("b")], bounds);
    expect(tile!.rect.w / tile!.rect.h).toBeCloseTo(1600 / 900);
  });
});
