/** Zoom steps of the PDF viewer, as a share of "fit the width". */
export const PDF_ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3] as const;

/** The scale that makes a page `pageWidth` points wide fill `available` CSS pixels, times `zoom`. */
export function pageScale(pageWidth: number, available: number, zoom: number): number {
  if (pageWidth <= 0 || available <= 0) return 1;
  // On wide screens stop at 1.5× (about 900 px for A4): a readable page, not a wall of text.
  return Math.min(available / pageWidth, 1.5) * zoom;
}

/** The next zoom step up (+1) or down (-1), staying inside the list. */
export function stepZoom(zoom: number, direction: 1 | -1): number {
  const index = PDF_ZOOMS.findIndex((z) => z >= zoom);
  const here = index === -1 ? PDF_ZOOMS.length - 1 : index;
  const next = Math.min(Math.max(here + direction, 0), PDF_ZOOMS.length - 1);
  return PDF_ZOOMS[next] ?? zoom;
}

/** Canvas pixels for a CSS size: sharp on Retina screens, capped so huge zooms don't run out of memory. */
export function canvasRatio(cssWidth: number, cssHeight: number, devicePixelRatio: number): number {
  const max = 16_000_000; // pixels per page canvas, about 64 MB of RGBA
  const wanted = Math.max(devicePixelRatio, 1);
  const area = cssWidth * cssHeight * wanted * wanted;
  return area > max ? Math.sqrt(max / (cssWidth * cssHeight)) : wanted;
}

/**
 * The page being read: the last one whose top is above the middle of the view, or the last
 * page once the view reaches the end (a short last page never gets to the middle).
 */
export function currentPage(pageTops: readonly number[], middle: number, atEnd: boolean): number {
  if (atEnd) return Math.max(pageTops.length, 1);
  let page = 1;
  pageTops.forEach((top, i) => {
    if (top <= middle) page = i + 1;
  });
  return page;
}
