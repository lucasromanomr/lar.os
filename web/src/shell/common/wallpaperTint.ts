// The colour along the top of the wallpaper, given to the page background and to theme-color.
// Safari tints the strip behind the status bar (and its own toolbar) from those, not from the
// photo, so without this a light wallpaper sat under a dark band at the top of iPhone and iPad.

/** Average colour of RGBA pixel data, as `rgb(r g b)`; null when there are no opaque pixels. */
export function averageColor(data: ArrayLike<number>): string | null {
  let r = 0;
  let g = 0;
  let b = 0;
  let n = 0;
  for (let i = 0; i + 3 < data.length; i += 4) {
    if ((data[i + 3] ?? 0) < 128) continue;
    r += data[i] ?? 0;
    g += data[i + 1] ?? 0;
    b += data[i + 2] ?? 0;
    n += 1;
  }
  if (n === 0) return null;
  return `rgb(${Math.round(r / n)} ${Math.round(g / n)} ${Math.round(b / n)})`;
}

// The share of the image height sampled: about what sits under the status bar.
const TOP_SHARE = 0.12;

/** Samples the top strip of a loaded image; null when the browser cannot read it. */
export function topColor(image: CanvasImageSource & { naturalWidth: number; naturalHeight: number }): string | null {
  const canvas = document.createElement("canvas");
  canvas.width = 16;
  canvas.height = 4;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context || !image.naturalWidth || !image.naturalHeight) return null;
  try {
    context.drawImage(image, 0, 0, image.naturalWidth, image.naturalHeight * TOP_SHARE, 0, 0, 16, 4);
    return averageColor(context.getImageData(0, 0, 16, 4).data);
  } catch {
    return null;
  }
}

/** Paints `color` behind the page and in theme-color; null restores the theme defaults. */
export function applyTint(root: HTMLElement, color: string | null): void {
  if (color) root.style.setProperty("--wallpaper-tint", color);
  else root.style.removeProperty("--wallpaper-tint");
  for (const meta of root.ownerDocument.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')) {
    meta.dataset.original ??= meta.content;
    meta.content = color ?? meta.dataset.original;
  }
}

/** Loads `url` and tints the page with its top colour; returns a cancel function. */
export function tintFrom(url: string | null): () => void {
  const root = document.documentElement;
  if (!url) {
    applyTint(root, null);
    return () => {};
  }
  let live = true;
  const image = new Image();
  image.decoding = "async";
  image.onload = () => {
    if (live) applyTint(root, topColor(image));
  };
  image.src = url;
  return () => {
    live = false;
  };
}
