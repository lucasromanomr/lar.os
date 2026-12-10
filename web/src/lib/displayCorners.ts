// Phones and tablets with a home indicator have rounded screen corners. The web has no API for
// their radius, so it is estimated from the screen size (Apple's are about 47-55 pt on iPhone and
// 18 pt on iPad). Windows that reach the screen's corners (maximized, snapped) use a radius
// concentric with it, `--window-edge-radius`; full-screen app screens use `--display-radius`.

/** Typical corner radius of a phone screen and of a tablet screen, in CSS px. */
const PHONE = 50;
const TABLET = 18;
/** Smallest corner a window keeps, however tight the screen's own corner is. */
const MIN_WINDOW = 10;

type Screen = { coarse: boolean; insets: number[]; shortSide: number };

/** The screen's corner radius: 0 for a mouse or a screen without a home indicator (square corners, or a browser window). */
export function estimateDisplayRadius({ coarse, insets, shortSide }: Screen): number {
  if (!coarse || !insets.some((inset) => inset > 0)) return 0;
  return shortSide < 500 ? PHONE : TABLET;
}

/** A window corner `gap` px in from a screen corner of `radius` that runs parallel to it. */
export function concentricRadius(radius: number, gap: number): number {
  return Math.max(MIN_WINDOW, radius - gap);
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

/** Sets `--display-radius` and `--window-edge-radius` on <html> (only on rounded screens), now and after rotations. */
export function watchDisplayCorners(win: Window = window, gap = 8): void {
  const apply = () => {
    const radius = estimateDisplayRadius({
      coarse: win.matchMedia("(pointer: coarse)").matches,
      insets: safeInsets(win.document),
      shortSide: Math.min(win.screen.width, win.screen.height),
    });
    const root = win.document.documentElement.style;
    if (radius === 0) {
      root.removeProperty("--display-radius");
      root.removeProperty("--window-edge-radius");
      return;
    }
    root.setProperty("--display-radius", `${radius}px`);
    root.setProperty("--window-edge-radius", `${concentricRadius(radius, gap)}px`);
  };
  apply();
  win.addEventListener("resize", apply);
}
