import { describe, expect, it } from "vitest";
import { clampVolume, nextRate, playerAction } from "./playerKeys";

const press = (key: string, shiftKey = false) => ({ key, shiftKey, altKey: false, ctrlKey: false, metaKey: false });
const videos = { arrowKeys: "videos" as const, seekStep: 10 };
const seek = { arrowKeys: "seek" as const, seekStep: 15 };

describe("playerAction", () => {
  it("makes the arrows change video or seek as chosen, Shift doing the other", () => {
    expect(playerAction(press("ArrowRight"), videos)).toEqual({ kind: "video", delta: 1 });
    expect(playerAction(press("ArrowLeft", true), videos)).toEqual({ kind: "seek", seconds: -10 });
    expect(playerAction(press("ArrowRight"), seek)).toEqual({ kind: "seek", seconds: 15 });
    expect(playerAction(press("ArrowLeft", true), seek)).toEqual({ kind: "video", delta: -1 });
  });

  it("maps the fixed keys whatever the case", () => {
    expect(playerAction(press("J"), videos)).toEqual({ kind: "seek", seconds: -10 });
    expect(playerAction(press("ArrowUp"), videos)).toEqual({ kind: "volume", delta: 0.1 });
    expect(playerAction(press(" "), videos)).toEqual({ kind: "play" });
    expect(playerAction(press("m"), videos)).toEqual({ kind: "mute" });
    expect(playerAction(press("N", true), videos)).toEqual({ kind: "video", delta: 1 });
    expect(playerAction(press(">", true), videos)).toEqual({ kind: "rate", delta: 1 });
    expect(playerAction(press(","), videos)).toBeNull();
  });

  it("leaves shortcuts with modifiers and unknown keys alone", () => {
    expect(playerAction({ ...press("ArrowRight"), metaKey: true }, videos)).toBeNull();
    expect(playerAction(press("x"), videos)).toBeNull();
  });
});

describe("speed and volume", () => {
  it("steps through the offered speeds and stops at the ends", () => {
    expect(nextRate(1, 1)).toBe(1.25);
    expect(nextRate(1, -1)).toBe(0.75);
    expect(nextRate(2, 1)).toBe(2);
    expect(nextRate(0.5, -1)).toBe(0.5);
  });

  it("keeps the volume between 0 and 1 in tenths", () => {
    expect(clampVolume(0.95 + 0.1)).toBe(1);
    expect(clampVolume(0.30000000000000004)).toBe(0.3);
    expect(clampVolume(-0.1)).toBe(0);
  });
});
