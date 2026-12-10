// Which shell a screen gets: windows on a desktop, full-screen apps on a phone. Decided by the
// size of the page and the kind of pointer, never by user agent.

/** With a mouse or trackpad, from this width on. */
export const FINE_MIN_WIDTH = 900;
/**
 * Any pointer, once the page's shorter side reaches this: tablets in both orientations, opened
 * foldables, a large touch screen. No phone reaches it, in either orientation: the largest is
 * about 440 px on its short side, and a foldable's cover screen or a single Surface Duo screen
 * stays under it too (about 540). An iPad mini in Safari still has about 690 px of height.
 */
export const MIN_SHORT_SIDE = 600;

export const DESKTOP_QUERY = `(min-width: ${FINE_MIN_WIDTH}px) and (pointer: fine), (min-width: ${MIN_SHORT_SIDE}px) and (min-height: ${MIN_SHORT_SIDE}px)`;

/** What DESKTOP_QUERY says for a page of `width` x `height` CSS px. */
export function wantsDesktop(width: number, height: number, finePointer: boolean): boolean {
  return (finePointer && width >= FINE_MIN_WIDTH) || Math.min(width, height) >= MIN_SHORT_SIDE;
}
