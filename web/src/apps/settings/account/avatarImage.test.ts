import { describe, expect, it } from "vitest";
import { centredSquare } from "./avatarImage";

describe("centredSquare", () => {
  it("keeps the middle of the long side", () => {
    expect(centredSquare(4000, 3000)).toEqual({ x: 500, y: 0, side: 3000 });
    expect(centredSquare(1080, 1920)).toEqual({ x: 0, y: 420, side: 1080 });
    expect(centredSquare(256, 256)).toEqual({ x: 0, y: 0, side: 256 });
  });
});
