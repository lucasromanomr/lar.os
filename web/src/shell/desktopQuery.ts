// Which shell a screen gets: windows on a desktop, full-screen apps on a phone. Decided by the
// size of the page and the kind of pointer, never by user agent.

/** With a mouse or trackpad, from this width on. */
export const FINE_MIN_WIDTH = 900;
/**
 * On touch, from this width and height on. Low enough that an iPad in landscape still counts
 * with Safari's bars taking height (an iPad mini in Safari is about 1133 x 690), high enough
 * that no phone held sideways does (the largest are about 950 x 440).
 */
export const TOUCH_MIN_WIDTH = 1024;
export const TOUCH_MIN_HEIGHT = 600;

export const DESKTOP_QUERY = `(min-width: ${FINE_MIN_WIDTH}px) and (pointer: fine), (min-width: ${TOUCH_MIN_WIDTH}px) and (min-height: ${TOUCH_MIN_HEIGHT}px)`;

/** What DESKTOP_QUERY says for a page of `width` x `height` CSS px. */
export function wantsDesktop(width: number, height: number, finePointer: boolean): boolean {
  return (finePointer && width >= FINE_MIN_WIDTH) || (width >= TOUCH_MIN_WIDTH && height >= TOUCH_MIN_HEIGHT);
}
