// Measures how far an installed iOS app's layout falls short of the screen. Coming back from
// the background, iOS can leave the home-screen app's layout viewport shorter than the screen
// (by a status bar, and sometimes by much more), with every size the page can read in CSS,
// `100lvh` included, reporting the short height. The screen itself still has its real size, so
// the shortfall is measured against it and handed to CSS as `--screen-gap`
// (design/tokens/layout.css), which stretches the full-screen layers to the real bottom edge.

/** The parts of `window` the measurement reads; a plain object in tests. */
export type ScreenWindow = {
  innerWidth: number;
  innerHeight: number;
  screen: { width: number; height: number; orientation?: { type: string } };
  navigator: { standalone?: boolean };
};

/** Whether the screen is upright, from the screen itself (the layout may be too short to tell). */
function upright(win: ScreenWindow): boolean {
  const type = win.screen.orientation?.type;
  if (type) return type.startsWith("portrait");
  return win.innerHeight >= win.innerWidth;
}

/**
 * Pixels missing at the bottom of the layout, or 0. Only for the iOS home-screen app
 * (`navigator.standalone`, which only iOS sets) filling the whole screen width: a Split View or
 * Stage Manager window is meant to be smaller, and Android's screen size counts its system bars.
 * Shortfalls over half the screen are taken as a bad reading and ignored.
 */
export function screenGap(win: ScreenWindow): number {
  if (win.navigator.standalone !== true) return 0;
  const short = Math.min(win.screen.width, win.screen.height);
  const long = Math.max(win.screen.width, win.screen.height);
  const [width, height] = upright(win) ? [short, long] : [long, short];
  if (Math.abs(win.innerWidth - width) > 1) return 0;
  const gap = Math.round(height - win.innerHeight);
  return gap >= 2 && gap <= height / 2 ? gap : 0;
}

/** Writes the current shortfall to `--screen-gap` on the root, or clears it. Returns the gap. */
export function applyScreenGap(win: Window = window): number {
  const gap = screenGap(win as unknown as ScreenWindow);
  const style = win.document.documentElement.style;
  if (gap > 0) style.setProperty("--screen-gap", `${gap}px`);
  else style.removeProperty("--screen-gap");
  return gap;
}
