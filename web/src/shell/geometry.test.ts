import { describe, expect, it } from "vitest";
import {
  KEEP_VISIBLE,
  MIN_SIZE,
  SNAP_GAP,
  TITLE_H,
  clampRect,
  missionLayout,
  resizeRect,
  snapRect,
  snapZoneAt,
  unsnapRect,
} from "./geometry";

const screen = { width: 1440, height: 872 };
const area = { width: 1440, height: 796 };

describe("clampRect", () => {
  it("keeps the title bar on screen and part of the window visible", () => {
    expect(clampRect({ x: -2000, y: 5000, w: 600, h: 400 }, area)).toEqual({
      x: KEEP_VISIBLE - 600,
      y: area.height - TITLE_H,
      w: 600,
      h: 400,
    });
  });

  it("enforces the minimum size but never more than the screen", () => {
    expect(clampRect({ x: 0, y: 0, w: 10, h: 10 }, area)).toMatchObject({ w: MIN_SIZE.w, h: MIN_SIZE.h });
    expect(clampRect({ x: 0, y: 0, w: 5000, h: 5000 }, area)).toMatchObject({ w: 1440, h: 796 });
    expect(clampRect({ x: 0, y: 0, w: 10, h: 10 }, { width: 200, height: 100 })).toMatchObject({ w: 200, h: 100 });
  });

  it("honours a per-app minimum", () => {
    expect(clampRect({ x: 0, y: 0, w: 10, h: 10 }, area, { w: 500, h: 300 })).toMatchObject({ w: 500, h: 300 });
  });
});

describe("resizeRect", () => {
  const start = { x: 100, y: 100, w: 600, h: 400 };

  it("grows from the south-east corner", () => {
    expect(resizeRect(start, "se", 50, 30)).toEqual({ x: 100, y: 100, w: 650, h: 430 });
  });

  it("moves the origin when dragging north or west", () => {
    expect(resizeRect(start, "nw", -20, -10)).toEqual({ x: 80, y: 90, w: 620, h: 410 });
  });

  it("stops at the minimum size and keeps the opposite edge fixed", () => {
    const r = resizeRect(start, "w", 1000, 0);
    expect(r.w).toBe(MIN_SIZE.w);
    expect(r.x + r.w).toBe(start.x + start.w);
    expect(resizeRect(start, "n", 0, 1000).h).toBe(MIN_SIZE.h);
    expect(resizeRect(start, "e", -1000, 0, { w: 450, h: 300 }).w).toBe(450);
  });
});

describe("snapZoneAt", () => {
  it("is null away from the edges", () => {
    expect(snapZoneAt({ x: 700, y: 400 }, screen)).toBeNull();
    expect(snapZoneAt({ x: 20, y: 400 }, screen)).toBeNull();
  });

  it("fills on the top edge, including the menu bar above it", () => {
    expect(snapZoneAt({ x: 700, y: 0 }, screen)).toBe("fill");
    expect(snapZoneAt({ x: 700, y: -20 }, screen)).toBe("fill");
  });

  it("halves on the side edges", () => {
    expect(snapZoneAt({ x: 0, y: 400 }, screen)).toBe("left");
    expect(snapZoneAt({ x: 1440, y: 400 }, screen)).toBe("right");
    expect(snapZoneAt({ x: 1435, y: 400 }, screen)).toBe("right");
  });

  it("quarters near the corners", () => {
    expect(snapZoneAt({ x: 0, y: 30 }, screen)).toBe("top-left");
    expect(snapZoneAt({ x: 1440, y: 10 }, screen)).toBe("top-right");
    expect(snapZoneAt({ x: 0, y: 860 }, screen)).toBe("bottom-left");
    expect(snapZoneAt({ x: 1440, y: 860 }, screen)).toBe("bottom-right");
    expect(snapZoneAt({ x: 30, y: 0 }, screen)).toBe("top-left");
    expect(snapZoneAt({ x: 1420, y: 0 }, screen)).toBe("top-right");
  });
});

describe("snapRect", () => {
  it("fills the usable area minus the gap", () => {
    expect(snapRect("fill", area)).toEqual({ x: SNAP_GAP, y: SNAP_GAP, w: 1440 - 16, h: 796 - 16 });
  });

  it("splits halves with one gap between them", () => {
    const left = snapRect("left", area);
    const right = snapRect("right", area);
    expect(left.x).toBe(SNAP_GAP);
    expect(right.x - (left.x + left.w)).toBeGreaterThanOrEqual(SNAP_GAP);
    expect(right.x + right.w).toBe(area.width - SNAP_GAP);
    expect(left.h).toBe(area.height - 2 * SNAP_GAP);
  });

  it("splits quarters in both directions", () => {
    const tl = snapRect("top-left", area);
    const br = snapRect("bottom-right", area);
    expect(br.y - (tl.y + tl.h)).toBeGreaterThanOrEqual(SNAP_GAP);
    expect(br.y + br.h).toBe(area.height - SNAP_GAP);
    expect(tl.w).toBe(br.w);
  });
});

describe("unsnapRect", () => {
  it("restores the previous size keeping the pointer proportion along the title", () => {
    const snapped = { x: 8, y: 8, w: 1000, h: 700 };
    const previous = { x: 300, y: 200, w: 500, h: 400 };
    const pointer = { x: 758, y: 30 }; // 75 % across the snapped title bar
    const r = unsnapRect(snapped, previous, pointer);
    expect(r.w).toBe(500);
    expect(r.h).toBe(400);
    expect((pointer.x - r.x) / r.w).toBeCloseTo(0.75);
    expect(pointer.y - r.y).toBe(22);
  });

  it("keeps the pointer inside the title bar", () => {
    const r = unsnapRect({ x: 0, y: 0, w: 800, h: 600 }, { x: 0, y: 0, w: 400, h: 300 }, { x: 400, y: 300 });
    expect(300 - r.y).toBeLessThan(TITLE_H);
  });
});

describe("missionLayout", () => {
  it("is empty without windows", () => {
    expect(missionLayout([], area)).toEqual([]);
  });

  it("never scales a window up and keeps tiles inside the area", () => {
    const tiles = missionLayout([{ x: 0, y: 0, w: 300, h: 200 }], area);
    expect(tiles[0]!.scale).toBe(1);
    expect(tiles[0]!.x).toBeGreaterThan(0);
  });

  it("gives each window its own cell without overlap", () => {
    const rects = [
      { x: 0, y: 0, w: 1200, h: 700 },
      { x: 100, y: 50, w: 900, h: 600 },
      { x: 400, y: 100, w: 800, h: 500 },
    ];
    const tiles = missionLayout(rects, area);
    const boxes = tiles.map((t, i) => ({ x: t.x, y: t.y, w: rects[i]!.w * t.scale, h: rects[i]!.h * t.scale }));
    for (const b of boxes) {
      expect(b.x).toBeGreaterThanOrEqual(0);
      expect(b.x + b.w).toBeLessThanOrEqual(area.width);
      expect(b.y + b.h).toBeLessThanOrEqual(area.height);
    }
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i]!;
        const b = boxes[j]!;
        const overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        expect(overlap).toBe(false);
      }
    }
  });
});
