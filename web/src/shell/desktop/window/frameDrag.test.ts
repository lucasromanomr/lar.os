// @vitest-environment happy-dom
import type { PointerEvent as ReactPointerEvent } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { startFrameDrag } from "./frameDrag";
import type { DragMove } from "./pointerDrag";

function setup() {
  const frame = document.createElement("section");
  frame.dataset.window = "files";
  const handle = frame.appendChild(document.createElement("header"));
  document.body.append(frame);
  handle.setPointerCapture = vi.fn();
  const event = { currentTarget: handle, pointerId: 9, button: 0, isPrimary: true, clientX: 0, clientY: 0, preventDefault: vi.fn() };
  const fire = (type: string, x: number, pointerId = 9) =>
    handle.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: x, pointerId }));
  const rect = { x: 10, y: 20, w: 400, h: 300 };
  const win = { id: "files", z: 1, rect, zone: null, restore: null, minimized: false, min: { w: 300, h: 200 } };
  const project = vi.fn(({ dx }: DragMove) => ({ ...rect, x: rect.x + dx, w: rect.w + dx }));
  const commit = vi.fn();
  vi.useFakeTimers();
  startFrameDrag(event as unknown as ReactPointerEvent<HTMLElement>, win, { width: 800, height: 600 }, project, commit);
  return { frame, fire, project, commit };
}

afterEach(() => {
  vi.useRealTimers();
  document.body.replaceChildren();
});

it("draws the latest sample once per display frame and commits only the final release", () => {
  const { frame, fire, project, commit } = setup();
  for (let x = 1; x <= 30; x++) fire("pointermove", x);
  fire("pointermove", 99, 20);
  fire("pointerup", 99, 20);
  vi.advanceTimersToNextFrame();
  expect(project).toHaveBeenCalledOnce();
  expect(frame.style.translate).toBe("40px 20px");
  expect(frame.style.width).toBe("430px");
  expect(commit).not.toHaveBeenCalled();
  fire("pointermove", 45);
  fire("pointerup", 50);
  vi.advanceTimersToNextFrame();
  expect(commit).toHaveBeenCalledExactlyOnceWith({ x: 60, y: 20, w: 450, h: 300 }, expect.objectContaining({ cancelled: false }));
  expect(frame.hasAttribute("data-adjusting")).toBe(false);
  expect(frame.style.width).toBe("450px");
});

it("flushes a cancelled drag at its last valid position and ignores later events", () => {
  const { fire, commit } = setup();
  fire("pointermove", 900);
  fire("lostpointercapture", 0);
  fire("pointerup", 10);
  vi.advanceTimersToNextFrame();
  expect(commit).toHaveBeenCalledExactlyOnceWith({ x: 680, y: 20, w: 800, h: 300 }, expect.objectContaining({ cancelled: true }));
});

it("does not write to a closed window or commit a click", () => {
  const click = setup();
  click.fire("pointerup", 0);
  expect(click.commit).not.toHaveBeenCalled();
  const { frame, fire, project, commit } = setup();
  fire("pointermove", 35);
  frame.remove();
  vi.advanceTimersToNextFrame();
  fire("pointerup", 40);
  expect(project).not.toHaveBeenCalled();
  expect(commit).not.toHaveBeenCalled();
});
