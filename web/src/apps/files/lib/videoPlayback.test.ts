import { describe, expect, it } from "vitest";
import { afterError, formatClock, hasNoPicture, seekStart } from "./videoPlayback";

describe("videoPlayback", () => {
  it("falls back to conversion once, then gives up", () => {
    expect(afterError("direct")).toBe("converted");
    expect(afterError("converted")).toBe("failed");
  });

  it("treats sound without picture as unplayable", () => {
    expect(hasNoPicture({ videoWidth: 0, videoHeight: 0 })).toBe(true);
    expect(hasNoPicture({ videoWidth: 1280, videoHeight: 720 })).toBe(false);
  });

  it("formats clock times", () => {
    expect(formatClock(65)).toBe("1:05");
    expect(formatClock(3723)).toBe("1:02:03");
    expect(formatClock(Number.NaN)).toBe("0:00");
  });

  it("keeps seeks inside the video", () => {
    expect(seekStart(-5, 100)).toBe(0);
    expect(seekStart(99.5, 100)).toBe(97);
    expect(seekStart(42.7, null)).toBe(42);
  });
});
