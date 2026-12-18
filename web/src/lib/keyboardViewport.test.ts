// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { isTyping, keyboardResized, watchKeyboard } from "./keyboardViewport";
import { settleViewport } from "./viewport";

describe("isTyping", () => {
  it("is true for fields that raise a keyboard", () => {
    const text = document.createElement("input");
    const area = document.createElement("textarea");
    const search = Object.assign(document.createElement("input"), { type: "search" });
    expect([text, area, search].map((el) => isTyping(el))).toEqual([true, true, true]);
  });

  it("is false for buttons, toggles and nothing", () => {
    const box = Object.assign(document.createElement("input"), { type: "checkbox" });
    expect([document.createElement("button"), box, null, document.body].map((el) => isTyping(el))).toEqual([
      false,
      false,
      false,
      false,
    ]);
  });
});

describe("touch keyboard", () => {
  const visual = Object.assign(new EventTarget(), { scale: 1, height: 900, offsetTop: 0 });
  let stop: () => void;
  beforeEach(() => {
    vi.useFakeTimers();
    Object.assign(visual, { scale: 1, height: 900, offsetTop: 0 });
    vi.stubGlobal("innerWidth", 820);
    vi.stubGlobal("innerHeight", 900);
    vi.stubGlobal("visualViewport", visual);
    vi.stubGlobal("navigator", { maxTouchPoints: 5 });
    document.body.innerHTML = '<div role="dialog" style="position: fixed"><input></div><button>Save</button>';
    stop = watchKeyboard(window);
  });
  afterEach(() => {
    stop();
    document.body.replaceChildren();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  function resize(width: number, height: number) {
    vi.stubGlobal("innerWidth", width);
    vi.stubGlobal("innerHeight", height);
    visual.height = height;
    window.dispatchEvent(new Event("resize"));
  }

  it("ignores small changes and releases the held height on rotation or Split View", () => {
    document.querySelector("input")!.focus();
    resize(820, 860);
    expect(keyboardResized()).toBe(true);
    vi.advanceTimersByTime(500);
    expect(keyboardResized()).toBe(false);
    resize(820, 480);
    expect(keyboardResized()).toBe(true);
    resize(480, 440);
    expect(keyboardResized()).toBe(false);
  });

  it("keeps the window steady during dismissal and releases it even without a final resize", () => {
    document.querySelector("input")!.focus();
    resize(820, 480);
    document.querySelector("button")!.focus();
    vi.advanceTimersByTime(200);
    expect(keyboardResized()).toBe(true);
    vi.advanceTimersByTime(400);
    expect(keyboardResized()).toBe(false);
  });

  it("respects native panning inside an embedded app", () => {
    const frame = document.createElement("iframe");
    const active = vi.spyOn(document, "activeElement", "get").mockReturnValue(frame);
    visual.height = 460;
    visual.offsetTop = 180;
    expect(settleViewport()).toBe(false);
    active.mockRestore();
  });

  it("lifts only an obscured surface and lets native panning and pinch zoom take over", () => {
    const field = document.querySelector("input")!;
    const surface = field.parentElement!;
    field.getBoundingClientRect = () => new DOMRect(20, 580, 140, 40);
    field.focus();
    visual.height = 420;
    function change() {
      visual.dispatchEvent(new Event("resize"));
      vi.runAllTimers();
    }
    change();
    expect(surface.dataset.keyboardLift).toBe("");
    visual.offsetTop = 240;
    change();
    expect(surface.dataset.keyboardLift).toBeUndefined();
    visual.offsetTop = 0;
    visual.scale = 2;
    change();
    expect(surface.dataset.keyboardLift).toBeUndefined();
  });
});
