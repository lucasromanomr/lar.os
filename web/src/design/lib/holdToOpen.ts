import type { PointerEvent as ReactPointerEvent } from "react";
import { placeMenu, touchPlacement } from "./menuPlacement";

/** How long a finger stays down before the context menu opens. */
export const HOLD_MS = 500;
/** How far a finger may drift during the hold; farther is a drag or a scroll. */
export const HOLD_SLOP = 10;

/**
 * Opens an element's context menu when a finger or pen rests on it for {@link HOLD_MS}.
 *
 * iOS never sends `contextmenu` for a long press, and Radix's own long press is skipped when
 * the element's pointerdown handler calls `preventDefault` (every draggable icon does) and is
 * cancelled by the smallest finger jitter. This runs in the capture phase, tolerates
 * {@link HOLD_SLOP} pixels and, when it fires:
 * - sends `contextmenu`, with the place for the menu chosen by `touchPlacement` (above or below
 *   what was pressed, out from under the finger), and a short buzz where the device has one;
 * - sends `pointercancel`, so a drag that started on the same press ends without moving;
 * - swallows the click that follows the lift, so the element does not also open.
 *
 * Areas can nest (a widget inside a home screen with its own menu): a press inside an inner
 * area (`[data-menu-area]`) belongs to that area only.
 */
export function holdToOpen(event: ReactPointerEvent<HTMLElement>): void {
  if (event.pointerType === "mouse" || !event.isPrimary) return;
  const target = event.currentTarget;
  if (event.target instanceof Element && event.target.closest("[data-menu-area]") !== target) return;
  const { pointerId, clientX, clientY } = event;

  const stop = () => {
    window.clearTimeout(timer);
    window.removeEventListener("pointermove", move, true);
    window.removeEventListener("pointerup", stop, true);
    window.removeEventListener("pointercancel", stop, true);
  };
  const move = (e: PointerEvent) => {
    if (e.pointerId === pointerId && Math.hypot(e.clientX - clientX, e.clientY - clientY) > HOLD_SLOP) stop();
  };
  const fire = () => {
    stop();
    swallowNextClick();
    target.dispatchEvent(new PointerEvent("pointercancel", { bubbles: true, pointerId, pointerType: event.pointerType }));
    const placement = touchPlacement(target.getBoundingClientRect(), clientX, clientY, { width: window.innerWidth, height: window.innerHeight });
    const open = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: placement.x, clientY: placement.y });
    placeMenu(open, placement);
    // Android buzzes; iOS has no vibration API for pages.
    navigator.vibrate?.(8);
    target.dispatchEvent(open);
  };

  const timer = window.setTimeout(fire, HOLD_MS);
  window.addEventListener("pointermove", move, true);
  window.addEventListener("pointerup", stop, true);
  window.addEventListener("pointercancel", stop, true);
}

/** Drops the click the browser sends when the finger lifts after a hold (within a second). */
function swallowNextClick(): void {
  const swallow = (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    done();
  };
  const done = () => {
    window.clearTimeout(expiry);
    window.removeEventListener("click", swallow, true);
  };
  const expiry = window.setTimeout(done, 1000);
  window.addEventListener("click", swallow, true);
}
