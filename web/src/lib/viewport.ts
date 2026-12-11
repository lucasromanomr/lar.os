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

import { applyScreenGap } from "./screenGap";

/** Delays after a viewport change at which to check again: browsers report the final size late. */
const SETTLE_DELAYS = [0, 120, 350, 700];

function editing(doc: Document): boolean {
  const el = doc.activeElement;
  if (!(el instanceof HTMLElement)) return false;
  return el.isContentEditable || el.matches("input:not([type=checkbox], [type=radio], [type=button], [type=submit], [type=range]), textarea, select");
}

/**
 * Undoes any document scroll. While a text field has focus the browser may scroll to keep it
 * above the keyboard, so nothing is touched then; leaving the field settles again.
 */
export function settleViewport(win: Window = window): boolean {
  const doc = win.document;
  if (editing(doc)) return false;
  const panned = (win.visualViewport?.offsetTop ?? 0) !== 0 || (win.visualViewport?.offsetLeft ?? 0) !== 0;
  const scrolled = panned || win.scrollX !== 0 || win.scrollY !== 0 || doc.documentElement.scrollTop !== 0 || doc.body.scrollTop !== 0;
  if (!scrolled) return false;
  win.scrollTo(0, 0);
  doc.documentElement.scrollTop = 0;
  doc.body.scrollTop = 0;
  return true;
}

/**
 * Undoes a page zoom that slipped through (iOS lets a pinch start before script can stop it,
 * and keeps the zoom after a rotation). Rewriting the viewport tag makes Safari snap back to
 * scale 1. Skipped while a text field has focus, where the keyboard may pan the view.
 */
export function resetZoom(win: Window = window): boolean {
  const scale = win.visualViewport?.scale ?? 1;
  if (Math.abs(scale - 1) < 0.01 || editing(win.document)) return false;
  const meta = win.document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
  if (!meta) return false;
  const content = meta.content;
  // A different value first, then the real one: setting the same text again is ignored.
  meta.content = `${content}, minimum-scale=1`;
  meta.content = content;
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
  if (root.dataset.relayout !== undefined) return;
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
  for (const delay of SETTLE_DELAYS) {
    const timer = win.setTimeout(() => {
      timers.delete(timer);
      settleViewport(win);
      resetZoom(win);
      applyScreenGap(win);
    }, delay);
    timers.add(timer);
  }
}

/** Watches rotations, resizes, the on-screen keyboard, stray scrolls and returns to the app. Returns a function that stops. */
export function watchViewport(win: Window = window): () => void {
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
  // iOS pans the visual viewport (keyboard, a pinch that got through) without a window scroll.
  vv?.addEventListener("scroll", settle);
  settle();
  return () => {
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
