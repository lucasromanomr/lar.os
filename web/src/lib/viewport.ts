// Keeps the page pinned to the screen on phones and tablets. iOS Safari (and some Android
// browsers) can leave the document scrolled after a rotation, a window resize (Split View,
// Stage Manager, foldables) or the keyboard closing. Every layer of LarOS is `position:
// fixed`, so that leftover scroll shows up as an empty band at the top or bottom, with the
// whole interface pushed to one side. The page itself never scrolls (only panels inside it
// do), so any document scroll is a leftover and is undone here.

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
  const scrolled = win.scrollX !== 0 || win.scrollY !== 0 || doc.documentElement.scrollTop !== 0 || doc.body.scrollTop !== 0;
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

/** Settles now and a few more times while the browser finishes a rotation or resize. */
function settleSoon(win: Window, timers: Set<number>): void {
  for (const delay of SETTLE_DELAYS) {
    const timer = win.setTimeout(() => {
      timers.delete(timer);
      settleViewport(win);
      resetZoom(win);
    }, delay);
    timers.add(timer);
  }
}

/** Watches rotations, resizes, the on-screen keyboard and stray scrolls. Returns a function that stops. */
export function watchViewport(win: Window = window): () => void {
  const timers = new Set<number>();
  const settle = () => settleSoon(win, timers);
  // Leaving a field (keyboard closing): wait for focus to land elsewhere first.
  const blurred = () => win.setTimeout(settle, 0);
  const vv = win.visualViewport;
  win.addEventListener("resize", settle);
  win.addEventListener("orientationchange", settle);
  win.addEventListener("scroll", settle, { passive: true });
  win.addEventListener("pageshow", settle);
  win.document.addEventListener("focusout", blurred);
  vv?.addEventListener("resize", settle);
  // iOS pans the visual viewport (keyboard, a pinch that got through) without a window scroll.
  vv?.addEventListener("scroll", settle);
  settle();
  return () => {
    win.removeEventListener("resize", settle);
    win.removeEventListener("orientationchange", settle);
    win.removeEventListener("scroll", settle);
    win.removeEventListener("pageshow", settle);
    win.document.removeEventListener("focusout", blurred);
    vv?.removeEventListener("resize", settle);
    vv?.removeEventListener("scroll", settle);
    for (const timer of timers) win.clearTimeout(timer);
  };
}
