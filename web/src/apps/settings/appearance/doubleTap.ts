// Two taps or clicks on the same wallpaper in quick succession open its preview. Mobile Safari
// sends no reliable dblclick, so the picker times its own clicks.

/** Longest gap between the two taps of a double tap, in ms. */
export const DOUBLE_TAP_MS = 350;

export type Tap = { id: string; at: number };

/** Whether a tap on `id` at `at` completes a double tap after `last`. */
export function isDoubleTap(last: Tap | null, id: string, at: number): boolean {
  return last !== null && last.id === id && at - last.at <= DOUBLE_TAP_MS;
}
