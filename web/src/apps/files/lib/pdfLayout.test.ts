import { describe, expect, it } from "vitest";
import { canvasRatio, currentPage, pageScale, stepZoom } from "./pdfLayout";

describe("pdfLayout", () => {
  it("fits the width, capped at 1.5× the page size", () => {
    expect(pageScale(600, 300, 1)).toBe(0.5);
    expect(pageScale(600, 3000, 1)).toBe(1.5);
    expect(pageScale(600, 600, 1.5)).toBe(1.5);
    expect(pageScale(0, 600, 1)).toBe(1);
  });

  it("steps through the zoom list and stops at its ends", () => {
    expect(stepZoom(1, 1)).toBe(1.25);
    expect(stepZoom(1, -1)).toBe(0.75);
    expect(stepZoom(0.5, -1)).toBe(0.5);
    expect(stepZoom(3, 1)).toBe(3);
  });

  it("tells the page being read from where the pages start", () => {
    expect(currentPage([0, 500, 1000], 200, false)).toBe(1);
    expect(currentPage([0, 500, 1000], 700, false)).toBe(2);
    expect(currentPage([0, 500, 1000], 900, true)).toBe(3);
    expect(currentPage([], 0, false)).toBe(1);
  });

  it("keeps Retina sharpness unless the canvas gets too big", () => {
    expect(canvasRatio(800, 1000, 2)).toBe(2);
    expect(canvasRatio(800, 1000, 0.5)).toBe(1);
    expect(canvasRatio(4000, 5000, 3)).toBeCloseTo(Math.sqrt(16_000_000 / 20_000_000));
  });
});
