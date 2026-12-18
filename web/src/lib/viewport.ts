// Keeps the page pinned to the screen on phones and tablets. iOS Safari (and some Android
// browsers) can leave the document scrolled after a rotation, a window resize (Split View,
// Stage Manager, foldables) or the keyboard closing. Every layer of LarOS is `position:
// fixed`, so that leftover scroll shows up as an empty band at the top or bottom, with the
// whole interface pushed to one side. The page itself never scrolls (only panels inside it
// do), so any document scroll is a leftover and is undone here.
//
// Coming back to the app (home-screen app or tab switched back to) is the worst case: iOS
// restores an old scroll or visual-viewport offset without sending scroll or resize events,
// and can keep fixed layers laid out for the old bars, which cuts off the top of the screen.

import { frameFocused, isTyping, keyboardResized, watchKeyboard } from "./keyboardViewport";
import { applyScreenGap } from "./screenGap";

/** Delays after a viewport change at which to check again: browsers report the final size late. */
const SETTLE_DELAYS = [0, 120, 350, 700];

function pageZoomed(win: Window): boolean {
  return Math.abs((win.visualViewport?.scale ?? 1) - 1) >= 0.01;
}

/**
 * Undoes document scroll at the default zoom. A zoomed page can pan, and a text field may need
 * scrolling to stay visible above the keyboard. The viewport settles again when those end.
 */
export function settleViewport(win: Window = window): boolean {
  const doc = win.document;
  if (pageZoomed(win) || isTyping(doc.activeElement)) return false;
  const vv = win.visualViewport;
  if (frameFocused(doc) && (keyboardResized(doc) || (vv && vv.height < win.innerHeight))) return false;
  const panned = (win.visualViewport?.offsetTop ?? 0) !== 0 || (win.visualViewport?.offsetLeft ?? 0) !== 0;
  const scrolled = panned || win.scrollX !== 0 || win.scrollY !== 0 || doc.documentElement.scrollTop !== 0 || doc.body.scrollTop !== 0;
  if (!scrolled) return false;
  win.scrollTo(0, 0);
  doc.documentElement.scrollTop = 0;
  doc.body.scrollTop = 0;
  return true;
}

/**
 * Makes the browser lay the page out and paint it again from scratch: for two frames the root
 * grows by a pixel and carries `data-relayout`, which puts the interface on a fresh compositing
 * layer (design/base/reset.css). iOS then recomputes the fixed layers and safe areas it kept from
 * before the app went to the background, and redraws the glass panes, whose blurred backdrop
 * and background it can leave blank after a resume. Two frames, not one: a change undone in the
 * next frame's callback would never reach the screen.
 */
export function relayout(win: Window = window): void {
  const root = win.document.documentElement;
  if (pageZoomed(win) || root.dataset.relayout !== undefined) return;
  root.dataset.relayout = "";
  root.style.minHeight = "calc(100% + 1px)";
  win.requestAnimationFrame(() => {
    win.requestAnimationFrame(() => {
      root.style.minHeight = "";
      delete root.dataset.relayout;
    });
  });
}

/** Settles now and a few more times while the browser finishes a rotation or resize. */
function settleSoon(win: Window, timers: Set<number>): void {
  // A pinch or a pan at a zoomed scale can deliver many visual-viewport events.
  if (pageZoomed(win)) return;
  for (const timer of timers) win.clearTimeout(timer);
  timers.clear();
  for (const delay of SETTLE_DELAYS) {
    const timer = win.setTimeout(() => {
      timers.delete(timer);
      if (pageZoomed(win)) return;
      settleViewport(win);
      applyScreenGap(win);
    }, delay);
    timers.add(timer);
  }
}

/** Watches rotations, resizes, the on-screen keyboard, stray scrolls and returns to the app. Returns a function that stops. */
export function watchViewport(win: Window = window): () => void {
  const stopKeyboard = watchKeyboard(win);
  const timers = new Set<number>();
  const settle = () => settleSoon(win, timers);
  // Leaving a field (keyboard closing): wait for focus to land elsewhere first.
  const blurred = () => win.setTimeout(settle, 0);
  // Back from the background: lay out again, then settle while the bars finish moving.
  const resumed = () => {
    if (win.document.visibilityState !== "visible") return;
    relayout(win);
    settle();
  };
  // A new window size (rotation, Split View, Stage Manager): lay out again too, since iOS can
  // keep fixed layers sized for the old one.
  const resized = () => {
    relayout(win);
    settle();
  };
  const vv = win.visualViewport;
  win.addEventListener("resize", resized);
  win.addEventListener("orientationchange", resized);
  win.addEventListener("scroll", settle, { passive: true });
  win.addEventListener("pageshow", resumed);
  win.addEventListener("focus", resumed);
  win.document.addEventListener("visibilitychange", resumed);
  win.document.addEventListener("focusout", blurred);
  vv?.addEventListener("resize", settle);
  // A keyboard, pan, or pinch can change the visual viewport without a window scroll.
  vv?.addEventListener("scroll", settle);
  settle();
  return () => {
    stopKeyboard();
    win.removeEventListener("resize", resized);
    win.removeEventListener("orientationchange", resized);
    win.removeEventListener("scroll", settle);
    win.removeEventListener("pageshow", resumed);
    win.removeEventListener("focus", resumed);
    win.document.removeEventListener("visibilitychange", resumed);
    win.document.removeEventListener("focusout", blurred);
    vv?.removeEventListener("resize", settle);
    vv?.removeEventListener("scroll", settle);
    for (const timer of timers) win.clearTimeout(timer);
  };
}
