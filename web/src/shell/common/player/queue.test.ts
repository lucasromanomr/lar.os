import { describe, expect, it } from "vitest";
import { buildQueue, formatTime, nextIndex, previousAction, trackFolder, trackTitle } from "./queue";

const a = { path: "Music/a.mp3", name: "a.mp3" };
const b = { path: "Music/b.flac", name: "b.flac" };

describe("queue rules", () => {
  it("moves to the next track and stops at the end", () => {
    expect(nextIndex(0, 2)).toBe(1);
    expect(nextIndex(1, 2)).toBeNull();
  });

  it("restarts the track when past three seconds or on the first track", () => {
    expect(previousAction(1, 10)).toBe("restart");
    expect(previousAction(0, 1)).toBe("restart");
    expect(previousAction(1, 2)).toBe(0);
  });

  it("queues the whole folder from the picked track", () => {
    expect(buildQueue(b, [a, b])).toEqual({ queue: [a, b], index: 1 });
    expect(buildQueue(b, [a])).toEqual({ queue: [b], index: 0 });
  });

  it("shows a title without the extension and the parent folder", () => {
    expect(trackTitle(a)).toBe("a");
    expect(trackTitle({ path: ".hidden", name: ".hidden" })).toBe(".hidden");
    expect(trackFolder({ path: "Music/Album/a.mp3", name: "a.mp3" })).toBe("Album");
    expect(trackFolder({ path: "a.mp3", name: "a.mp3" })).toBe("");
  });

  it("formats clock times", () => {
    expect(formatTime(65.9)).toBe("1:05");
    expect(formatTime(3723)).toBe("1:02:03");
    expect(formatTime(Number.NaN)).toBe("0:00");
  });
});
