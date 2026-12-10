/** How far (px) from the pointer icons still grow, and how much the one under it grows. */
export const MAGNIFY_RANGE = 150;
export const MAGNIFY_MAX = 1.65;

/**
 * Scale for each Dock item given the pointer's x. `centers` are the items' centres in the
 * resting layout (not the magnified one), so the result never feeds back into itself.
 * The falloff is a raised cosine: 1 at the pointer, smoothly down to 0 at `range`.
 */
export function magnify(centers: readonly number[], pointer: number | null, max = MAGNIFY_MAX, range = MAGNIFY_RANGE): number[] {
  return centers.map((c) => {
    if (pointer === null) return 1;
    const d = Math.abs(pointer - c);
    if (d >= range) return 1;
    return 1 + (max - 1) * ((Math.cos((Math.PI * d) / range) + 1) / 2);
  });
}

/** Centres of items laid out from 0 with the given widths and gap. */
export function restingCenters(widths: readonly number[], gap: number): number[] {
  let x = 0;
  return widths.map((w) => {
    const c = x + w / 2;
    x += w + gap;
    return c;
  });
}
