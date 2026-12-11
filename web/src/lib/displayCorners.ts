// Phones and tablets with a home indicator have rounded screen corners. The web has no API for
// their radius, so it is estimated from the screen size (Apple's are about 47-55 pt on iPhone and
// 18 pt on iPad). Windows keep their own, quieter corner radius; where a screen corner is rounder
// than a window's, the desktop workspace keeps a small gap from the screen edge
// (`--display-gap`), so a maximized or snapped window never runs under the screen's curve.

/** Typical corner radius of a phone screen and of a tablet screen, in CSS px. */
const PHONE = 50;
const TABLET = 18;
/** A window's corner radius (`--radius-2xl`), in CSS px. */
export const WINDOW_RADIUS = 28;

type Screen = { coarse: boolean; insets: number[]; shortSide: number };

/** The screen's corner radius: 0 for a mouse or a screen without a home indicator (square corners, or a browser window). */
export function estimateDisplayRadius({ coarse, insets, shortSide }: Screen): number {
  if (!coarse || !insets.some((inset) => inset > 0)) return 0;
  return shortSide < 500 ? PHONE : TABLET;
}

/**
 * The gap that keeps a corner of radius `inner` fully inside a screen corner of radius `outer`:
 * along the diagonal the two arcs meet when the inset is (outer − inner)(1 − 1/√2).
 */
export function cornerGap(outer: number, inner = WINDOW_RADIUS): number {
  return outer <= inner ? 0 : Math.ceil((outer - inner) * (1 - Math.SQRT1_2));
}

function safeInsets(doc: Document): number[] {
  const probe = doc.createElement("div");
  probe.style.cssText = "position:fixed;visibility:hidden;padding:env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left)";
  doc.body.append(probe);
  const style = getComputedStyle(probe);
  const insets = [style.paddingTop, style.paddingRight, style.paddingBottom, style.paddingLeft].map((v) => Number.parseFloat(v) || 0);
  probe.remove();
  return insets;
}

/** Sets `--display-gap` on <html> (only on screens rounder than a window), now and after rotations. */
export function watchDisplayCorners(win: Window = window): void {
  const apply = () => {
    const radius = estimateDisplayRadius({
      coarse: win.matchMedia("(pointer: coarse)").matches,
      insets: safeInsets(win.document),
      shortSide: Math.min(win.screen.width, win.screen.height),
    });
    const gap = cornerGap(radius);
    const root = win.document.documentElement.style;
    if (gap === 0) root.removeProperty("--display-gap");
    else root.setProperty("--display-gap", `${gap}px`);
  };
  apply();
  win.addEventListener("resize", apply);
}
